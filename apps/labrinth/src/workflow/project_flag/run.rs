use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use temporalio_client::{
    WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::{
    ActivityOptions, WorkflowContext, WorkflowResult,
    activities::{ActivityContext, ActivityError},
};
use temporalio_workflow::ContinueAsNewOptions;

use super::{PROJECT_FLAG_TASK_QUEUE, run_rules};
use crate::{
    database::{
        PgPool, ReadOnlyPgPool,
        models::{
            DBProjectId, DBUserId,
            project_flag_item::{
                DBProjectFlagRule, DBProjectFlagRun, DBProjectFlagRunResult,
                ProjectFlagRunOutcomeCounts, ProjectFlagRunSummary,
            },
        },
    },
    models::ids::ProjectFlagRunId,
    queue::moderation::project_flag::ProjectFlagEngine,
    util::temporal::TemporalClient,
};

const BATCH_SIZE: usize = 64;

const BATCHES_PER_EXECUTION: usize = 100;

pub use crate::database::models::project_flag_item::ProjectFlagRunStatus as RunStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSnapshot {
    pub rules: Vec<DBProjectFlagRule>,
    pub modules: HashMap<String, String>,
}

impl RunSnapshot {
    pub(crate) fn rule_definition(
        rule: &DBProjectFlagRule,
    ) -> serde_json::Value {
        serde_json::json!({ "id": rule.id, "name": rule.name, "params": rule.params })
    }

    pub(crate) fn content_hash(&self) -> Result<blake3::Hash> {
        let mut rules = self.rules.iter().collect::<Vec<_>>();
        rules.sort_by_key(|rule| rule.id.0);
        let rules = rules
            .into_iter()
            .map(Self::rule_definition)
            .collect::<Vec<_>>();
        super::scan_cache::rules_input_hash(&serde_json::json!({
            "rules": rules, "modules": self.modules,
        }))
    }
}

#[cfg(test)]
mod ruleset_tests {
    use super::*;
    use crate::database::models::DBProjectFlagRuleId;

    fn snapshot() -> RunSnapshot {
        RunSnapshot {
            rules: vec![DBProjectFlagRule {
                id: DBProjectFlagRuleId(1),
                name: "test".into(),
                created_by: None,
                created_at: chrono::Utc::now(),
                updated_by: None,
                updated_at: chrono::Utc::now(),
                params: serde_json::from_value(serde_json::json!({
                    "expression": "[]", "decision_questions": {"q": {"question": "Question", "include_context": ["title"]}},
                }))
                .unwrap(),
                enabled: true,
            }],
            modules: HashMap::from([(
                "shared".into(),
                "fn test() { [] }".into(),
            )]),
        }
    }

    #[test]
    fn ignores_editor_metadata_and_rule_order() {
        let mut snapshot = snapshot();
        let mut second = snapshot.rules[0].clone();
        second.id = DBProjectFlagRuleId(2);
        snapshot.rules.push(second);
        let hash = snapshot.content_hash().unwrap();
        snapshot.rules.reverse();
        snapshot.rules[0].updated_at += chrono::Duration::seconds(1);
        snapshot.rules[0].created_at += chrono::Duration::seconds(1);
        snapshot.rules[0].updated_by =
            Some(crate::database::models::DBUserId(42));
        assert_eq!(hash, snapshot.content_hash().unwrap());
    }

    #[test]
    fn tracks_rule_identity_name_parameters_and_modules() {
        let original = snapshot();
        let hash = original.content_hash().unwrap();
        let mut changed = original.clone();
        changed.rules[0].id = DBProjectFlagRuleId(2);
        assert_ne!(hash, changed.content_hash().unwrap());
        let mut changed = original.clone();
        changed.rules[0].name.push('!');
        assert_ne!(hash, changed.content_hash().unwrap());
        let mut changed = original.clone();
        changed.rules[0].params.expression.push(' ');
        assert_ne!(hash, changed.content_hash().unwrap());
        let mut changed = original.clone();
        changed.rules[0]
            .params
            .decision_questions
            .get_mut("q")
            .unwrap()
            .question = "Different".into();
        assert_ne!(hash, changed.content_hash().unwrap());
        let mut changed = original;
        changed
            .modules
            .insert("shared".into(), "fn test() { [1] }".into());
        assert_ne!(hash, changed.content_hash().unwrap());
    }
}

/// Temporal workflow ID for a run, using the same base62 ID exposed by the API.
pub fn workflow_id(id: ProjectFlagRunId) -> String {
    format!("project-flag-run:{id}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunMetadata {
    pub id: ProjectFlagRunId,
    pub started_by: ProjectFlagRunUser,
    pub total_projects: i64,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub ruleset_id: uuid::Uuid,
}

pub use crate::database::models::project_flag_item::ProjectFlagRunUser;

pub async fn start(
    temporal: &TemporalClient,
    pool: &PgPool,
    input: RunInput,
) -> Result<()> {
    let id = input.metadata.id;
    DBProjectFlagRun::insert(
        id,
        input.metadata.ruleset_id,
        input.metadata.total_projects,
        &input.projects,
        DBUserId::from(input.metadata.started_by.id),
        input.metadata.started_at,
        pool,
    )
    .await?;
    if let Err(error) = temporal
        .client
        .start_workflow(
            ProjectFlagRunWorkflow::run,
            input,
            WorkflowStartOptions::new(PROJECT_FLAG_TASK_QUEUE, workflow_id(id))
                .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
                .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
                .build(),
        )
        .await
    {
        let _ = sqlx::query!(
            r#"DELETE FROM project_flag_runs WHERE id = $1"#,
            id.0 as i64
        )
        .execute(pool)
        .await;
        return Err(error).context("starting project flag run workflow");
    }
    Ok(())
}

#[workflow]
#[derive(Default)]
pub struct ProjectFlagRunWorkflow;

#[workflow_methods]
impl ProjectFlagRunWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        input: RunInput,
    ) -> WorkflowResult<()> {
        let id = input.metadata.id;
        match run_inner(ctx, input).await {
            Ok(()) => Ok(()),
            Err(termination) => {
                if matches!(
                    &termination,
                    temporalio_sdk::WorkflowTermination::Failed(_)
                ) {
                    let error = format!("{termination:?}");
                    let _ = ctx
                        .execute_activity(
                            RunActivities::mark_failed,
                            MarkFailedInput { id, error },
                            ActivityOptions::start_to_close_timeout(
                                Duration::from_secs(60),
                            ),
                        )
                        .await;
                }
                Err(termination)
            }
        }
    }
}

async fn run_inner(
    ctx: &mut WorkflowContext<ProjectFlagRunWorkflow>,
    mut input: RunInput,
) -> WorkflowResult<()> {
    for _ in 0..BATCHES_PER_EXECUTION {
        let end = (input.offset + BATCH_SIZE).min(input.projects.len());
        let projects = input.projects[input.offset..end].to_vec();
        if projects.is_empty() {
            ctx.execute_activity(
                RunActivities::finalize,
                input.metadata.id,
                ActivityOptions::start_to_close_timeout(Duration::from_secs(
                    600,
                )),
            )
            .await?;
            return Ok(());
        }
        ctx.execute_activity(
            RunActivities::evaluate_batch,
            BatchInput {
                id: input.metadata.id,
                ruleset_id: input.metadata.ruleset_id,
                projects,
            },
            ActivityOptions::start_to_close_timeout(Duration::from_secs(600)),
        )
        .await?;
        input.offset = end;
    }
    input.projects.drain(..input.offset);
    input.offset = 0;
    ctx.continue_as_new(input, ContinueAsNewOptions::default())?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunInput {
    pub metadata: RunMetadata,
    pub projects: Vec<DBProjectId>,
    pub offset: usize,
}

impl RunInput {
    pub fn new(
        id: ProjectFlagRunId,
        mut projects: Vec<DBProjectId>,
        started_by: ProjectFlagRunUser,
        ruleset_id: uuid::Uuid,
    ) -> Self {
        projects.sort_unstable_by_key(|id| id.0);
        projects.dedup_by_key(|id| id.0);
        Self {
            metadata: RunMetadata {
                id,
                started_by,
                total_projects: projects.len() as i64,
                started_at: chrono::Utc::now(),
                ruleset_id,
            },
            projects,
            offset: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchInput {
    pub id: ProjectFlagRunId,
    pub ruleset_id: uuid::Uuid,
    pub projects: Vec<DBProjectId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkFailedInput {
    pub id: ProjectFlagRunId,
    pub error: String,
}

pub struct RunActivities {
    pub pool: PgPool,
    pub engine: ProjectFlagEngine,
}

#[activities]
impl RunActivities {
    #[activity]
    pub async fn finalize(
        self: Arc<Self>,
        ctx: ActivityContext,
        id: ProjectFlagRunId,
    ) -> Result<(), ActivityError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .context("starting project flag summary transaction")?;
        let status = lock_run(&mut transaction, id).await?;
        if ctx.is_cancelled() || status != Some(RunStatus::Running) {
            return Err(ActivityError::from(anyhow!(
                "project flag run is no longer running"
            )));
        }
        let summary =
            DBProjectFlagRunResult::finalize_summary(id, &mut transaction)
                .await?;
        DBProjectFlagRun::mark_completed(id, &summary, &mut transaction)
            .await?;
        transaction
            .commit()
            .await
            .context("committing project flag run summary")?;
        Ok(())
    }

    #[activity]
    pub async fn mark_failed(
        self: Arc<Self>,
        _ctx: ActivityContext,
        input: MarkFailedInput,
    ) -> Result<(), ActivityError> {
        DBProjectFlagRun::mark_failed(
            input.id,
            RunStatus::Failed,
            &input.error,
            &self.pool,
        )
        .await?;
        Ok(())
    }

    #[activity]
    pub async fn evaluate_batch(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: BatchInput,
    ) -> Result<(), ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::from(anyhow!(
                "project flag activity cancelled"
            )));
        }
        let snapshot = crate::database::models::project_flag_item::project_flag_ruleset_snapshot(&self.pool, input.ruleset_id)
            .await?.context("project flag run snapshot missing")?;
        tokio::select! {
            result = run_rules::scan_batch(&self.engine, &self.pool, Some(input.id), input.projects, snapshot, &ctx) => result.map_err(ActivityError::from),
            _ = ctx.cancelled() => Err(ActivityError::from(anyhow!("project flag activity cancelled"))),
        }
    }
}

/// Recently polling activity-worker identities, not a guarantee of available capacity.
pub async fn num_workers(temporal: &TemporalClient) -> Result<usize> {
    use temporalio_client::{NamespacedClient, grpc::WorkflowService};
    use temporalio_common::protos::temporal::api::{
        enums::v1::TaskQueueType, taskqueue::v1::TaskQueue,
        workflowservice::v1::DescribeTaskQueueRequest,
    };
    let mut client = temporal.client.clone();
    let response = client
        .describe_task_queue(temporalio_client::tonic::Request::new(
            DescribeTaskQueueRequest {
                namespace: temporal.client.namespace(),
                task_queue: Some(TaskQueue {
                    name: PROJECT_FLAG_TASK_QUEUE.into(),
                    ..Default::default()
                }),
                task_queue_type: TaskQueueType::Activity as i32,
                ..Default::default()
            },
        ))
        .await
        .context("describing project flag activity workers")?
        .into_inner();
    Ok(response
        .pollers
        .into_iter()
        .map(|poller| poller.identity)
        .collect::<HashSet<_>>()
        .len())
}

use temporalio_client::{NamespacedClient, grpc::WorkflowService};
use temporalio_common::protos::temporal::api::{
    common::v1::WorkflowExecution,
    workflowservice::v1::{
        DeleteWorkflowExecutionRequest, GetWorkflowExecutionHistoryRequest,
        TerminateWorkflowExecutionRequest,
    },
};

/// Reads the frozen summary stored in Postgres once the run completed.
pub async fn summary(
    pool: &ReadOnlyPgPool,
    id: ProjectFlagRunId,
) -> Result<Option<ProjectFlagRunSummary>> {
    let run = DBProjectFlagRun::get(id, pool).await?;
    Ok(run
        .filter(|run| run.status == RunStatus::Completed)
        .map(|run| ProjectFlagRunSummary {
            flag_counts: run.flag_counts,
            total_flagged: run.total_flagged,
            total_by_outcome: ProjectFlagRunOutcomeCounts {
                approved: run.total_approved,
                withheld: run.total_withheld,
            },
            total_errors: run.total_errors,
        }))
}

pub async fn describe(
    pool: &ReadOnlyPgPool,
    id: ProjectFlagRunId,
) -> Result<Option<DBProjectFlagRun>> {
    DBProjectFlagRun::get(id, pool).await
}

pub async fn list(
    pool: &ReadOnlyPgPool,
    limit: usize,
    offset: usize,
    running_only: bool,
) -> Result<Vec<DBProjectFlagRun>> {
    DBProjectFlagRun::list(limit as i64, offset as i64, running_only, pool)
        .await
}

/// Locks the run row and reports its status, serializing deletion and result writes.
pub async fn lock_run(
    transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
    id: ProjectFlagRunId,
) -> Result<Option<RunStatus>> {
    let status: Option<String> = sqlx::query_scalar!(
        r#"SELECT status FROM project_flag_runs WHERE id = $1 FOR UPDATE"#,
        id.0 as i64,
    )
    .fetch_optional(&mut *transaction)
    .await
    .context("locking project flag run")?;
    Ok(status.as_deref().map(RunStatus::from_db))
}

pub async fn delete(
    temporal: &TemporalClient,
    pool: &PgPool,
    id: ProjectFlagRunId,
) -> Result<()> {
    let mut transaction = pool
        .begin()
        .await
        .context("starting project flag run deletion")?;
    lock_run(&mut transaction, id).await?;
    let mut rpc = temporal.client.clone();
    let execution = WorkflowExecution {
        workflow_id: workflow_id(id),
        run_id: String::new(),
    };
    let terminated = rpc
        .terminate_workflow_execution(temporalio_client::tonic::Request::new(
            TerminateWorkflowExecutionRequest {
                namespace: temporal.client.namespace(),
                workflow_execution: Some(execution.clone()),
                reason: "deleted by moderator".into(),
                ..Default::default()
            },
        ))
        .await;
    if let Err(error) = terminated
        && !matches!(
            error.code(),
            temporalio_client::tonic::Code::NotFound
                | temporalio_client::tonic::Code::FailedPrecondition
        )
    {
        return Err(error).context("terminating project flag run");
    }
    let mut executions = Vec::new();
    let mut execution = execution;
    loop {
        let history = rpc
            .get_workflow_execution_history(
                temporalio_client::tonic::Request::new(
                    GetWorkflowExecutionHistoryRequest {
                        namespace: temporal.client.namespace(),
                        execution: Some(execution.clone()),
                        maximum_page_size: 1,
                        ..Default::default()
                    },
                ),
            )
            .await;
        let history = match history {
            Ok(response) => response.into_inner(),
            Err(error)
                if error.code() == temporalio_client::tonic::Code::NotFound =>
            {
                break;
            }
            Err(error) => {
                return Err(error)
                    .context("reading project flag continuation chain");
            }
        };
        use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
        let started = history
            .history
            .and_then(|h| h.events.into_iter().next())
            .and_then(|event| event.attributes)
            .context("missing project flag workflow start event")?;
        let Attributes::WorkflowExecutionStartedEventAttributes(started) =
            started
        else {
            return Err(anyhow!(
                "unexpected project flag workflow start event"
            ));
        };
        executions.push(execution.clone());
        if started.continued_execution_run_id.is_empty() {
            break;
        }
        execution.run_id = started.continued_execution_run_id;
    }
    for execution in executions.into_iter().rev() {
        let deleted = rpc
            .delete_workflow_execution(temporalio_client::tonic::Request::new(
                DeleteWorkflowExecutionRequest {
                    namespace: temporal.client.namespace(),
                    workflow_execution: Some(execution),
                },
            ))
            .await;
        if let Err(error) = deleted
            && error.code() != temporalio_client::tonic::Code::NotFound
        {
            return Err(error).context("deleting temporal project flag run");
        }
    }
    sqlx::query!(
        r#"DELETE FROM project_flags WHERE run_id = $1 AND NOT (active OR (what->>'retain_when_resolved')::bool = TRUE)"#,
        id.0 as i64
    )
    .execute(&mut transaction)
    .await
    .context("deleting inactive run flags")?;
    sqlx::query!(
        r#"DELETE FROM project_flag_runs WHERE id = $1"#,
        id.0 as i64
    )
    .execute(&mut transaction)
    .await
    .context("deleting project flag run")?;

    transaction
        .commit()
        .await
        .context("committing project flag run deletion")?;
    Ok(())
}

pub async fn num_scanning(pool: &ReadOnlyPgPool) -> Result<i64> {
    let runs = DBProjectFlagRun::list(i64::MAX, 0, true, pool).await?;
    let ids = runs.iter().map(|r| r.id).collect::<Vec<_>>();
    let counts = DBProjectFlagRunResult::counts(&ids, pool).await?;
    Ok(runs
        .iter()
        .map(|r| {
            (r.total_projects - counts.get(&r.id).map_or(0, |c| c.num_scanned))
                .max(0)
        })
        .sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::models::DBUserId;

    fn run_id() -> ProjectFlagRunId {
        ProjectFlagRunId(ariadne::ids::random_base62(8))
    }

    #[test]
    fn selection_is_sorted_deduplicated_and_round_trips() {
        let input = RunInput::new(
            run_id(),
            vec![DBProjectId(3), DBProjectId(1), DBProjectId(3)],
            ProjectFlagRunUser {
                id: DBUserId(42).into(),
                username: "moderator".into(),
            },
            uuid::Uuid::now_v7(),
        );
        let restored: RunInput =
            serde_json::from_slice(&serde_json::to_vec(&input).unwrap())
                .unwrap();
        assert_eq!(restored.projects, vec![DBProjectId(1), DBProjectId(3)]);
        assert_eq!(restored.metadata.total_projects, 2);
        assert_eq!(restored.metadata.id, input.metadata.id);
        assert_eq!(restored.metadata.ruleset_id, input.metadata.ruleset_id);
        let mut missing_ruleset = serde_json::to_value(&input).unwrap();
        missing_ruleset["metadata"]
            .as_object_mut()
            .unwrap()
            .remove("ruleset_id");
        assert!(serde_json::from_value::<RunInput>(missing_ruleset).is_err());
    }
    #[test]
    fn continuation_preserves_original_metadata() {
        let mut input = RunInput::new(
            run_id(),
            vec![DBProjectId(1), DBProjectId(2)],
            ProjectFlagRunUser {
                id: DBUserId(42).into(),
                username: "moderator".into(),
            },
            uuid::Uuid::now_v7(),
        );
        let metadata = serde_json::to_value(&input.metadata).unwrap();
        input.projects.drain(..1);
        let restored: RunInput =
            serde_json::from_value(serde_json::to_value(input).unwrap())
                .unwrap();
        assert_eq!(restored.projects, vec![DBProjectId(2)]);
        assert_eq!(serde_json::to_value(restored.metadata).unwrap(), metadata);
    }

    #[test]
    fn legacy_final_activity_result_decodes_without_summary() {
        let summary: Option<ProjectFlagRunSummary> =
            serde_json::from_str("null").unwrap();
        assert!(summary.is_none());
    }

    #[test]
    fn final_activity_summary_round_trips_with_zero_counts() {
        let value = serde_json::json!({
            "flag_counts": {}, "total_flagged": 0,
            "total_by_outcome": {"approved": 0, "withheld": 0},
            "total_errors": 0,
        });
        let summary: Option<ProjectFlagRunSummary> =
            serde_json::from_value(value.clone()).unwrap();
        let summary = summary.unwrap();
        assert!(summary.flag_counts.is_empty());
        assert_eq!(serde_json::to_value(summary).unwrap(), value);
    }

    #[test]
    fn final_activity_summary_ignores_legacy_total_projects() {
        let value = serde_json::json!({
            "flag_counts": {}, "total_flagged": 0,
            "total_by_outcome": {"approved": 0, "withheld": 0},
            "total_errors": 0,
        });
        let mut legacy = value.clone();
        legacy["total_projects"] = serde_json::json!(4);
        let summary: ProjectFlagRunSummary =
            serde_json::from_value(legacy).unwrap();
        assert_eq!(serde_json::to_value(summary).unwrap(), value);
    }

    #[test]
    fn run_status_round_trips_through_database_text() {
        for status in [
            RunStatus::Running,
            RunStatus::Completed,
            RunStatus::Failed,
            RunStatus::Canceled,
            RunStatus::Terminated,
            RunStatus::TimedOut,
            RunStatus::Unknown,
        ] {
            assert_eq!(RunStatus::from_db(status.as_str()), status);
        }
        assert_eq!(RunStatus::from_db("unexpected"), RunStatus::Unknown);
    }
}
