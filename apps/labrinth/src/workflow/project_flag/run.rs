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
use temporalio_common::error::ApplicationFailure;
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::{
    ActivityExecutionError, ChildWorkflowExecutionError, ChildWorkflowOptions,
    WorkflowContext, WorkflowResult, WorkflowTermination,
    activities::{ActivityContext, ActivityError},
};
use temporalio_workflow::ContinueAsNewOptions;

use super::{
    PROJECT_FLAG_TASK_QUEUE, ai_scan, heartbeat, image_scan, run_rules,
};
use crate::{
    database::{
        PgPool, ReadOnlyPgPool,
        models::{
            DBProjectFlagRunId, DBProjectId, DBUserId,
            project_flag_item::{
                DBProjectFlagRule, DBProjectFlagRun, DBProjectFlagRunResult,
                DecisionQuestion, ProjectFlagRuleRef,
                ProjectFlagRunOutcomeCounts, ProjectFlagRunSummary,
            },
        },
    },
    models::ids::{ProjectFlagRunId, ProjectId},
    queue::moderation::project_flag::ProjectFlagEngine,
    util::temporal::TemporalClient,
};

const BATCH_SIZE: i32 = 64;

const BATCHES_PER_EXECUTION: usize = 100;

/// Start-to-close timeout for evaluating one batch of a run.
const BATCH_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Batches are retried, then any remaining batch failure is recorded as a
/// per-project error so the rest of the run can continue.
const BATCH_ATTEMPTS: u32 = 5;

/// Maximum number of AI scan workflows triggered concurrently per batch.
const BATCH_AI_SCAN_CONCURRENCY: usize = 16;

/// Execution status of a run, as reported by Temporal.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Completed,
    Failed,
    Canceled,
    Terminated,
    TimedOut,
    ContinuedAsNew,
    /// Temporal could not be reached, or has no record of the run.
    Unknown,
}

impl From<i32> for RunStatus {
    fn from(value: i32) -> Self {
        match WorkflowExecutionStatus::try_from(value).ok() {
            Some(WorkflowExecutionStatus::Running) => Self::Running,
            Some(WorkflowExecutionStatus::Completed) => Self::Completed,
            Some(WorkflowExecutionStatus::Failed) => Self::Failed,
            Some(WorkflowExecutionStatus::Canceled) => Self::Canceled,
            Some(WorkflowExecutionStatus::Terminated) => Self::Terminated,
            Some(WorkflowExecutionStatus::TimedOut) => Self::TimedOut,
            Some(WorkflowExecutionStatus::ContinuedAsNew) => {
                Self::ContinuedAsNew
            }
            _ => Self::Unknown,
        }
    }
}

/// Execution state of a run, read from Temporal.
#[derive(Debug, Clone)]
pub struct RunState {
    pub status: RunStatus,
    pub closed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub error: Option<String>,
}

impl RunState {
    pub const UNKNOWN: Self = Self {
        status: RunStatus::Unknown,
        closed_at: None,
        error: None,
    };

    fn from_info(info: &WorkflowExecutionInfo) -> Self {
        Self {
            status: info.status.into(),
            closed_at: info.close_time.as_ref().and_then(|t| {
                chrono::DateTime::from_timestamp(t.seconds, t.nanos as u32)
            }),
            error: None,
        }
    }
}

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
pub fn workflow_id(id: DBProjectFlagRunId) -> String {
    format!("project-flag-run:{}", ProjectFlagRunId::from(id))
}

/// Records a new run in Postgres and starts its workflow.
///
/// `projects` is sorted and deduplicated; the workflow scans them in that
/// order, reading each batch back from the run's row.
pub async fn start(
    temporal: &TemporalClient,
    pool: &PgPool,
    id: DBProjectFlagRunId,
    ruleset_id: uuid::Uuid,
    mut projects: Vec<DBProjectId>,
    started_by: DBUserId,
) -> Result<()> {
    projects.sort_unstable_by_key(|id| id.0);
    projects.dedup_by_key(|id| id.0);
    DBProjectFlagRun::insert(
        id,
        ruleset_id,
        projects.len() as i64,
        &projects,
        started_by,
        chrono::Utc::now(),
        pool,
    )
    .await?;
    if let Err(error) = temporal
        .client
        .start_workflow(
            ProjectFlagRunWorkflow::run,
            RunInput { id, offset: 0 },
            WorkflowStartOptions::new(PROJECT_FLAG_TASK_QUEUE, workflow_id(id))
                .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
                .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
                .build(),
        )
        .await
    {
        if !workflow_started(temporal, id).await {
            let _ = sqlx::query!(
                r#"DELETE FROM project_flag_runs WHERE id = $1"#,
                id.0
            )
            .execute(pool)
            .await;
        }
        return Err(error).context("starting project flag run workflow");
    }
    Ok(())
}

/// Checks whether a run's workflow exists after a failed start request, since
/// Temporal may have accepted the workflow before the request failed.
///
/// Only returns `false` if Temporal confirms the workflow does not exist.
async fn workflow_started(
    temporal: &TemporalClient,
    id: DBProjectFlagRunId,
) -> bool {
    !matches!(
        temporal
            .client
            .get_workflow_handle::<ProjectFlagRunWorkflow>(workflow_id(id))
            .describe(temporalio_client::WorkflowDescribeOptions::default())
            .await,
        Err(temporalio_client::errors::WorkflowInteractionError::NotFound(_))
    )
}

#[workflow]
#[derive(Default)]
pub struct ProjectFlagRunWorkflow;

#[workflow_methods]
impl ProjectFlagRunWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        mut input: RunInput,
    ) -> WorkflowResult<()> {
        for _ in 0..BATCHES_PER_EXECUTION {
            let batch = ctx
                .start_child_workflow(
                    ProjectFlagRunBatchWorkflow::run,
                    input.clone(),
                    ChildWorkflowOptions::workflow_id(format!(
                        "project-flag-run-batch:{}:{}",
                        ProjectFlagRunId::from(input.id),
                        input.offset
                    )),
                )
                .await?;
            let scanned_any = match batch.result().await {
                Ok(scanned_any) => scanned_any,
                Err(error) if error.as_cancelled().is_some() => {
                    return Err(error.into());
                }
                Err(error @ ChildWorkflowExecutionError::Failed(_)) => {
                    ctx.execute_activity(
                        RunActivities::fail_batch,
                        FailBatchInput {
                            run: input.clone(),
                            error: error.to_string(),
                        },
                        super::activity_options(
                            super::LONG_ACTIVITY_TIMEOUT,
                            super::LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                            super::ACTIVITY_ATTEMPTS,
                        ),
                    )
                    .await?;
                    true
                }
                Err(error) => return Err(error.into()),
            };
            if !scanned_any {
                ctx.execute_activity(
                    RunActivities::finalize,
                    input.id,
                    super::activity_options(
                        super::LONG_ACTIVITY_TIMEOUT,
                        super::LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                        super::ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
                return Ok(());
            }
            input.offset += BATCH_SIZE;
        }
        ctx.continue_as_new(input, ContinueAsNewOptions::default())?;
        Ok(())
    }
}

#[workflow]
#[derive(Default)]
pub struct ProjectFlagRunBatchWorkflow;

#[workflow_methods]
impl ProjectFlagRunBatchWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        input: RunInput,
    ) -> WorkflowResult<bool> {
        let plan = match ctx
            .execute_activity(
                RunActivities::load_batch,
                input.clone(),
                super::activity_options(
                    super::ACTIVITY_TIMEOUT,
                    super::ACTIVITY_HEARTBEAT_TIMEOUT,
                    super::ACTIVITY_ATTEMPTS,
                ),
            )
            .await
        {
            Ok(plan) => plan,
            Err(error) if error.as_cancelled().is_some() => {
                return Err(error.into());
            }
            Err(error @ ActivityExecutionError::Failed(_)) => {
                ctx.execute_activity(
                    RunActivities::fail_batch,
                    FailBatchInput {
                        run: input,
                        error: error.to_string(),
                    },
                    super::activity_options(
                        super::LONG_ACTIVITY_TIMEOUT,
                        super::LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                        super::ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
                return Ok(true);
            }
            Err(error) => return Err(error.into()),
        };
        let Some(plan) = plan else {
            return Ok(false);
        };
        let mut ai_scan_errors = Vec::new();
        for chunk in plan.projects.chunks(BATCH_AI_SCAN_CONCURRENCY) {
            let results = {
                let ctx_ref: &WorkflowContext<Self> = ctx;
                temporalio_sdk::workflows::join_all(chunk.iter().copied().map(
                    |project_id| {
                        scan_project_ai(ctx_ref, project_id, &plan.questions)
                    },
                ))
                .await
            };
            for (project_id, result) in chunk.iter().copied().zip(results) {
                if let Some(error) = result? {
                    ai_scan_errors.push((project_id, error));
                }
            }
        }
        let scanned_any = match ctx
            .execute_activity(
                RunActivities::evaluate_batch,
                EvaluateBatchInput {
                    run: input.clone(),
                    ai_scan_errors,
                },
                super::activity_options(
                    BATCH_TIMEOUT,
                    super::LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                    BATCH_ATTEMPTS,
                ),
            )
            .await
        {
            Ok(scanned_any) => scanned_any,
            Err(error) if error.as_cancelled().is_some() => {
                return Err(error.into());
            }
            Err(error @ ActivityExecutionError::Failed(_)) => {
                ctx.execute_activity(
                    RunActivities::fail_batch,
                    FailBatchInput {
                        run: input,
                        error: error.to_string(),
                    },
                    super::activity_options(
                        super::LONG_ACTIVITY_TIMEOUT,
                        super::LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                        super::ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
                true
            }
            Err(error) => return Err(error.into()),
        };
        Ok(scanned_any)
    }
}

async fn scan_project_ai(
    ctx: &WorkflowContext<ProjectFlagRunBatchWorkflow>,
    project_id: ProjectId,
    questions: &[DecisionQuestion],
) -> WorkflowResult<Option<String>> {
    let (images, text) = temporalio_sdk::workflows::join!(
        image_scan::scan_project_images(
            ctx,
            project_id,
            super::ACTIVITY_ATTEMPTS,
        ),
        ai_scan::scan_project_questions(
            ctx,
            project_id,
            questions,
            super::ACTIVITY_ATTEMPTS,
        ),
    );
    let mut errors = Vec::new();
    for error in [images.err(), text.err()].into_iter().flatten() {
        match error {
            WorkflowTermination::Failed(failure) => {
                errors.push(failure.to_string());
            }
            other => return Err(other),
        }
    }
    Ok((!errors.is_empty()).then(|| errors.join("; ")))
}

/// Position of a run's workflow in the run's sorted project list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunInput {
    pub id: DBProjectFlagRunId,
    pub offset: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunBatchPlan {
    pub projects: Vec<ProjectId>,
    pub questions: Vec<DecisionQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateBatchInput {
    pub run: RunInput,
    #[serde(default)]
    pub ai_scan_errors: Vec<(ProjectId, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailBatchInput {
    pub run: RunInput,
    pub error: String,
}

pub struct RunActivities {
    pub pool: PgPool,
    pub engine: ProjectFlagEngine,
}

/// Fails an activity without retrying, for runs which were deleted while the
/// workflow was still running.
pub(super) fn run_deleted() -> ActivityError {
    ActivityError::application(ApplicationFailure::non_retryable(anyhow!(
        "project flag run was deleted"
    )))
}

async fn load_batch_plan(
    ctx: &ActivityContext,
    pool: &PgPool,
    id: DBProjectFlagRunId,
    offset: i32,
) -> Result<Option<(Vec<DBProjectId>, RunSnapshot)>, ActivityError> {
    let loading_batch =
        heartbeat::Progress::new(heartbeat::Stage::LoadingBatch)
            .with_position(0, BATCH_SIZE as usize)
            .with_offset(offset)
            .with_detail("loading batch project ids");
    heartbeat::record(ctx, loading_batch.clone()).await?;
    let (ruleset_id, projects) = heartbeat::keepalive(
        ctx,
        heartbeat::LONG_HEARTBEAT_INTERVAL,
        || loading_batch.clone(),
        DBProjectFlagRun::batch(id, offset, BATCH_SIZE, pool),
    )
    .await?
    .ok_or_else(run_deleted)?;
    if projects.is_empty() {
        return Ok(None);
    }
    let project_ids = projects
        .iter()
        .copied()
        .map(ProjectId::from)
        .collect::<Vec<_>>();
    heartbeat::record(
        ctx,
        heartbeat::Progress::new(heartbeat::Stage::LoadingBatch)
            .with_position(projects.len(), BATCH_SIZE as usize)
            .with_offset(offset)
            .with_ruleset_id(ruleset_id)
            .with_projects(project_ids.iter().copied())
            .with_detail("loaded batch project ids"),
    )
    .await?;
    let loading_ruleset =
        heartbeat::Progress::new(heartbeat::Stage::LoadingRuleset)
            .with_offset(offset)
            .with_ruleset_id(ruleset_id)
            .with_projects(project_ids.iter().copied())
            .with_detail("loading ruleset snapshot");
    heartbeat::record(ctx, loading_ruleset.clone()).await?;
    let snapshot = heartbeat::keepalive(
        ctx,
        heartbeat::LONG_HEARTBEAT_INTERVAL,
        || loading_ruleset.clone(),
        async {
            crate::database::models::project_flag_item::project_flag_ruleset_snapshot(
                pool, ruleset_id,
            )
            .await?
            .context("project flag run snapshot missing")
        },
    )
    .await?;
    heartbeat::record(
        ctx,
        heartbeat::Progress::new(heartbeat::Stage::LoadingRuleset)
            .with_offset(offset)
            .with_ruleset_id(ruleset_id)
            .with_projects(project_ids.iter().copied())
            .with_rules(snapshot.rules.iter().map(|rule| ProjectFlagRuleRef {
                id: rule.id.into(),
                name: rule.name.clone(),
            }))
            .with_detail("loaded ruleset snapshot"),
    )
    .await?;
    Ok(Some((projects, snapshot)))
}

#[activities]
impl RunActivities {
    #[activity]
    pub async fn finalize(
        self: Arc<Self>,
        ctx: ActivityContext,
        id: DBProjectFlagRunId,
    ) -> Result<(), ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::cancelled());
        }
        let starting = heartbeat::Progress::new(heartbeat::Stage::Finalizing)
            .with_detail("starting run summary transaction");
        heartbeat::record(&ctx, starting.clone()).await?;
        let mut transaction = heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || starting.clone(),
            self.pool.begin(),
        )
        .await
        .context("starting project flag summary transaction")?;
        let locking = heartbeat::Progress::new(heartbeat::Stage::Finalizing)
            .with_detail("locking run for finalization");
        heartbeat::record(&ctx, locking.clone()).await?;
        if !heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || locking.clone(),
            lock_run(&mut transaction, id),
        )
        .await?
        {
            return Err(run_deleted());
        }
        let aggregating =
            heartbeat::Progress::new(heartbeat::Stage::Finalizing)
                .with_detail("aggregating run summary");
        heartbeat::record(&ctx, aggregating.clone()).await?;
        let summary = heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || aggregating.clone(),
            DBProjectFlagRunResult::finalize_summary(id, &mut transaction),
        )
        .await?;
        let marking = heartbeat::Progress::new(heartbeat::Stage::Finalizing)
            .with_detail("marking run completed");
        heartbeat::record(&ctx, marking.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || marking.clone(),
            DBProjectFlagRun::mark_completed(id, &summary, &mut transaction),
        )
        .await?;
        let committing = heartbeat::Progress::new(heartbeat::Stage::Finalizing)
            .with_detail("committing run summary");
        heartbeat::record(&ctx, committing.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || committing.clone(),
            transaction.commit(),
        )
        .await
        .context("committing project flag run summary")?;
        Ok(())
    }

    #[activity]
    pub async fn load_batch(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: RunInput,
    ) -> Result<Option<RunBatchPlan>, ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::cancelled());
        }
        let Some((projects, snapshot)) =
            load_batch_plan(&ctx, &self.pool, input.id, input.offset).await?
        else {
            return Ok(None);
        };
        let questions = snapshot
            .rules
            .iter()
            .flat_map(|rule| rule.params.decision_questions.values().cloned())
            .collect();
        Ok(Some(RunBatchPlan {
            projects: projects.into_iter().map(ProjectId::from).collect(),
            questions,
        }))
    }

    /// Persists a per-project error for every project in a batch whose
    /// evaluation could not complete, so the run can continue.
    #[activity]
    pub async fn fail_batch(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: FailBatchInput,
    ) -> Result<(), ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::cancelled());
        }
        let loading = heartbeat::Progress::new(heartbeat::Stage::LoadingBatch)
            .with_offset(input.run.offset)
            .with_detail("loading failed batch project ids");
        heartbeat::record(&ctx, loading.clone()).await?;
        let (ruleset_id, projects) = heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || loading.clone(),
            DBProjectFlagRun::batch(
                input.run.id,
                input.run.offset,
                BATCH_SIZE,
                &self.pool,
            ),
        )
        .await?
        .ok_or_else(run_deleted)?;
        if projects.is_empty() {
            return Ok(());
        }
        let project_ids = projects
            .iter()
            .copied()
            .map(ProjectId::from)
            .collect::<Vec<_>>();
        let error = format!("batch evaluation failed: {}", input.error);
        let results = projects
            .into_iter()
            .map(|project_id| DBProjectFlagRunResult {
                run_id: Some(input.run.id),
                project_id,
                rules: Default::default(),
                proposed_review_outcome: None,
                error: Some(error.clone()),
            })
            .collect::<Vec<_>>();
        let count = results.len();
        let persisting =
            heartbeat::Progress::new(heartbeat::Stage::PersistingResults)
                .with_position(count, BATCH_SIZE as usize)
                .with_offset(input.run.offset)
                .with_ruleset_id(ruleset_id)
                .with_projects(project_ids.iter().copied())
                .with_detail("persisting failed batch project results");
        heartbeat::record(&ctx, persisting.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || persisting.clone(),
            DBProjectFlagRunResult::upsert_many(results, &self.pool, || {
                ctx.is_cancelled()
            }),
        )
        .await?;
        heartbeat::record(
            &ctx,
            heartbeat::Progress::new(heartbeat::Stage::PersistingResults)
                .with_position(count, BATCH_SIZE as usize)
                .with_offset(input.run.offset)
                .with_ruleset_id(ruleset_id)
                .with_projects(project_ids)
                .with_detail("persisted failed batch project results"),
        )
        .await?;
        Ok(())
    }

    /// Evaluates the batch of projects at the input's offset, returning whether
    /// there were any left to scan.
    #[activity]
    pub async fn evaluate_batch(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: EvaluateBatchInput,
    ) -> Result<bool, ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::cancelled());
        }
        let Some((projects, snapshot)) =
            load_batch_plan(&ctx, &self.pool, input.run.id, input.run.offset)
                .await?
        else {
            return Ok(false);
        };
        let ai_scan_errors = input
            .ai_scan_errors
            .into_iter()
            .map(|(project_id, error)| (DBProjectId::from(project_id), error))
            .collect::<HashMap<_, _>>();
        tokio::select! {
            result = run_rules::scan_batch(
                &self.engine,
                &self.pool,
                input.run.id,
                projects,
                snapshot,
                &ctx,
                &ai_scan_errors,
            ) => result?,
            _ = ctx.cancelled() => return Err(ActivityError::cancelled()),
        }
        Ok(true)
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
    enums::v1::{HistoryEventFilterType, WorkflowExecutionStatus},
    workflow::v1::WorkflowExecutionInfo,
    workflowservice::v1::{
        GetWorkflowExecutionHistoryRequest, TerminateWorkflowExecutionRequest,
    },
};

/// Returns the frozen summary of a completed run.
pub fn completed_summary(
    run: &DBProjectFlagRun,
) -> Option<ProjectFlagRunSummary> {
    run.completed_at.is_some().then(|| ProjectFlagRunSummary {
        flag_counts: run.flag_counts.clone(),
        total_flagged: run.total_flagged,
        total_by_outcome: ProjectFlagRunOutcomeCounts {
            approved: run.total_approved,
            withheld: run.total_withheld,
            rejected: run.total_rejected,
        },
        total_errors: run.total_errors,
    })
}

/// Reads the frozen summary stored in Postgres once the run has been finalized.
pub async fn summary(
    pool: &ReadOnlyPgPool,
    id: DBProjectFlagRunId,
) -> Result<Option<ProjectFlagRunSummary>> {
    let run = DBProjectFlagRun::get(id, pool).await?;
    Ok(run.as_ref().and_then(completed_summary))
}

pub async fn describe(
    pool: &ReadOnlyPgPool,
    id: DBProjectFlagRunId,
) -> Result<Option<DBProjectFlagRun>> {
    DBProjectFlagRun::get(id, pool).await
}

pub async fn list(
    pool: &ReadOnlyPgPool,
    limit: usize,
    offset: usize,
) -> Result<Vec<DBProjectFlagRun>> {
    DBProjectFlagRun::list(limit as i64, offset as i64, pool).await
}

/// Parses a run ID back out of a workflow ID created by [`workflow_id`].
fn run_id_from_workflow_id(workflow_id: &str) -> Option<DBProjectFlagRunId> {
    let id = workflow_id.strip_prefix("project-flag-run:")?;
    ariadne::ids::base62_impl::parse_base62(id)
        .ok()
        .map(|id| ProjectFlagRunId(id).into())
}

/// Lists executions of this workflow type matching a visibility query filter,
/// keyed by run ID. Executions which were continued as new are skipped, so each
/// run maps to its latest execution.
async fn list_executions(
    temporal: &TemporalClient,
    filter: &str,
) -> Result<HashMap<DBProjectFlagRunId, RunState>> {
    use futures::TryStreamExt;
    let query = format!(
        "WorkflowType = 'ProjectFlagRunWorkflow' AND ExecutionStatus != 'ContinuedAsNew' AND {filter}"
    );
    temporal
        .client
        .list_workflows(
            query,
            temporalio_client::WorkflowListOptions::default(),
        )
        .map_err(anyhow::Error::from)
        .try_filter_map(|execution| {
            let info = execution.raw();
            let entry = info
                .execution
                .as_ref()
                .and_then(|execution| {
                    run_id_from_workflow_id(&execution.workflow_id)
                })
                .map(|id| (id, RunState::from_info(info)));
            std::future::ready(Ok(entry))
        })
        .try_collect()
        .await
        .context("listing temporal project flag runs")
}

/// Fetches the execution state of many runs in a single visibility query.
///
/// This is best-effort: runs missing from Temporal, or all runs if Temporal
/// cannot be reached, are reported as [`RunState::UNKNOWN`]. Visibility is
/// eventually consistent, so very recent transitions may not be reflected yet.
pub async fn states(
    temporal: &TemporalClient,
    ids: &[DBProjectFlagRunId],
) -> HashMap<DBProjectFlagRunId, RunState> {
    if ids.is_empty() {
        return HashMap::new();
    }
    let workflow_ids = ids
        .iter()
        .map(|id| format!("'{}'", workflow_id(*id)))
        .collect::<Vec<_>>()
        .join(", ");
    let mut states = list_executions(
        temporal,
        &format!("WorkflowId IN ({workflow_ids})"),
    )
    .await
    .unwrap_or_else(|error| {
        tracing::warn!(
            "failed to fetch project flag run states from Temporal: {error:#}"
        );
        HashMap::new()
    });
    ids.iter()
        .map(|id| (*id, states.remove(id).unwrap_or(RunState::UNKNOWN)))
        .collect()
}

/// Describes the latest execution of a run, including the reason it closed
/// unsuccessfully. Returns `None` if Temporal has no record of the run.
pub async fn state(
    temporal: &TemporalClient,
    id: DBProjectFlagRunId,
) -> Result<Option<RunState>> {
    let description = match temporal
        .client
        .get_workflow_handle::<ProjectFlagRunWorkflow>(workflow_id(id))
        .describe(temporalio_client::WorkflowDescribeOptions::default())
        .await
    {
        Ok(description) => description,
        Err(temporalio_client::errors::WorkflowInteractionError::NotFound(
            _,
        )) => return Ok(None),
        Err(error) => return Err(error).context("describing project flag run"),
    };
    let info = description
        .raw_description
        .workflow_execution_info
        .context("missing temporal workflow information")?;
    let mut state = RunState::from_info(&info);
    let activity_errors = description
        .raw_description
        .pending_activities
        .iter()
        .filter_map(|activity| activity.last_failure.as_ref())
        .map(|failure| format!("{failure:?}"))
        .collect::<Vec<_>>();
    if !activity_errors.is_empty() {
        state.error = Some(activity_errors.join("\n"));
    }
    if matches!(
        state.status,
        RunStatus::Failed
            | RunStatus::TimedOut
            | RunStatus::Canceled
            | RunStatus::Terminated
    ) {
        let execution = info.execution.context("missing temporal execution")?;
        state.error = close_reason(temporal, execution).await?;
    }
    Ok(Some(state))
}

/// Like [`state`], but reports [`RunState::UNKNOWN`] instead of failing when
/// Temporal cannot be reached or has no record of the run.
pub async fn state_or_unknown(
    temporal: &TemporalClient,
    id: DBProjectFlagRunId,
) -> RunState {
    match state(temporal, id).await {
        Ok(state) => state.unwrap_or(RunState::UNKNOWN),
        Err(error) => {
            tracing::warn!(
                "failed to fetch state of project flag run {} from Temporal: {error:#}",
                ProjectFlagRunId::from(id)
            );
            RunState::UNKNOWN
        }
    }
}

async fn close_reason(
    temporal: &TemporalClient,
    execution: WorkflowExecution,
) -> Result<Option<String>> {
    use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;
    let mut rpc = temporal.client.clone();
    let history = rpc
        .get_workflow_execution_history(temporalio_client::tonic::Request::new(
            GetWorkflowExecutionHistoryRequest {
                namespace: temporal.client.namespace(),
                execution: Some(execution),
                history_event_filter_type: HistoryEventFilterType::CloseEvent
                    as i32,
                ..Default::default()
            },
        ))
        .await
        .context("reading project flag run close event")?
        .into_inner();
    Ok(history
        .history
        .into_iter()
        .flat_map(|h| h.events)
        .find_map(|event| match event.attributes? {
            Attributes::WorkflowExecutionFailedEventAttributes(a) => {
                a.failure.map(|f| format!("{f:?}"))
            }
            Attributes::WorkflowExecutionTimedOutEventAttributes(_) => {
                Some("workflow execution timed out".into())
            }
            Attributes::WorkflowExecutionCanceledEventAttributes(a) => {
                Some(format!("workflow execution canceled: {:?}", a.details))
            }
            Attributes::WorkflowExecutionTerminatedEventAttributes(a) => {
                Some(a.reason)
            }
            _ => None,
        }))
}

/// Locks the run row, serializing deletion and result writes.
///
/// Returns whether the run still exists.
pub async fn lock_run(
    transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
    id: DBProjectFlagRunId,
) -> Result<bool> {
    let exists = sqlx::query_scalar!(
        r#"SELECT 1 AS "one!" FROM project_flag_runs WHERE id = $1 FOR UPDATE"#,
        id.0,
    )
    .fetch_optional(&mut *transaction)
    .await
    .context("locking project flag run")?;
    Ok(exists.is_some())
}

/// Deletes a run's Postgres data: the run, its results, and its inactive flags.
/// Active and retained flags are kept, detached from the run.
///
/// The run's workflow is then terminated on a best-effort basis; if that fails,
/// the workflow fails on its own once it next reads or writes the run.
///
/// Returns `false` if the run does not exist.
pub async fn delete(
    temporal: &TemporalClient,
    pool: &PgPool,
    id: DBProjectFlagRunId,
) -> Result<bool> {
    let mut transaction = pool
        .begin()
        .await
        .context("starting project flag run deletion")?;
    if !lock_run(&mut transaction, id).await? {
        return Ok(false);
    }
    sqlx::query!(
        r#"
        DELETE FROM project_flags
        WHERE run_id = $1
            AND NOT (active OR COALESCE((what->>'retain_when_resolved')::bool, FALSE))
        "#,
        id.0
    )
    .execute(&mut transaction)
    .await
    .context("deleting inactive run flags")?;
    sqlx::query!(r#"DELETE FROM project_flag_runs WHERE id = $1"#, id.0)
        .execute(&mut transaction)
        .await
        .context("deleting project flag run")?;
    transaction
        .commit()
        .await
        .context("committing project flag run deletion")?;

    let terminated = temporal
        .client
        .clone()
        .terminate_workflow_execution(temporalio_client::tonic::Request::new(
            TerminateWorkflowExecutionRequest {
                namespace: temporal.client.namespace(),
                workflow_execution: Some(WorkflowExecution {
                    workflow_id: workflow_id(id),
                    run_id: String::new(),
                }),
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
        tracing::warn!(
            "failed to terminate deleted project flag run {}: {error}",
            ProjectFlagRunId::from(id)
        );
    }
    Ok(true)
}

/// Counts projects not yet scanned across all runs Temporal reports as running.
pub async fn num_scanning(
    temporal: &TemporalClient,
    pool: &ReadOnlyPgPool,
) -> Result<i64> {
    let ids = list_executions(temporal, "ExecutionStatus = 'Running'")
        .await?
        .into_keys()
        .collect::<Vec<_>>();
    let runs = DBProjectFlagRun::get_many(&ids, pool).await?;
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
    fn run_id() -> DBProjectFlagRunId {
        ProjectFlagRunId(ariadne::ids::random_base62(8)).into()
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
            "total_by_outcome": {"approved": 0, "withheld": 0, "rejected": 0},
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
        let mut value = value;
        value["total_by_outcome"]["rejected"] = serde_json::json!(0);
        let summary: ProjectFlagRunSummary =
            serde_json::from_value(legacy).unwrap();
        assert_eq!(serde_json::to_value(summary).unwrap(), value);
    }

    #[test]
    fn run_id_round_trips_through_workflow_id() {
        let id = run_id();
        assert_eq!(run_id_from_workflow_id(&workflow_id(id)), Some(id));
        assert_eq!(
            run_id_from_workflow_id(
                "project-flag-run:0190c6a0-0000-7000-8000-000000000000"
            ),
            None
        );
    }
}
