use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use temporalio_client::{
    WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_common::error::ApplicationFailure;
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::{
    ChildWorkflowOptions, WorkflowContext, WorkflowResult, WorkflowTermination,
    activities::{ActivityContext, ActivityError},
};
use temporalio_workflow::ContinueAsNewOptions;

use super::{
    PROJECT_FLAG_TASK_QUEUE, ReconcileProjectFlagsWorkflow, heartbeat,
    run::run_deleted,
};
use crate::{
    database::{
        PgPool,
        models::{DBProjectFlagRunId, project_flag_item::DBProjectFlagRun},
    },
    models::ids::{ProjectFlagRunId, ProjectId},
    util::temporal::TemporalClient,
};

const BATCH_SIZE: i32 = 64;

/// Continues as new after this many batches to bound workflow history size.
const BATCHES_PER_EXECUTION: usize = 10;

/// Maximum number of reconciliation child workflows started concurrently.
const CONCURRENCY: usize = 8;

const LOAD_BATCH_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyRunFailure {
    pub project_id: ProjectId,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyRunInput {
    pub id: DBProjectFlagRunId,
    pub offset: i32,
    #[serde(default)]
    pub failed_projects: Vec<ApplyRunFailure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyBatchInput {
    pub id: DBProjectFlagRunId,
    pub offset: i32,
}

pub fn workflow_id(id: DBProjectFlagRunId) -> String {
    format!("project-flag-run-apply:{}", ProjectFlagRunId::from(id))
}

/// Starts a reconciliation fan-out for every project in a run's frozen list.
///
/// Repeated calls while the workflow is running reuse it; completed workflows
/// may be started again.
pub async fn start(
    temporal: &TemporalClient,
    id: DBProjectFlagRunId,
) -> Result<()> {
    temporal
        .client
        .start_workflow(
            ApplyProjectFlagRunWorkflow::run,
            ApplyRunInput {
                id,
                offset: 0,
                failed_projects: Vec::new(),
            },
            WorkflowStartOptions::new(PROJECT_FLAG_TASK_QUEUE, workflow_id(id))
                .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
                .id_reuse_policy(WorkflowIdReusePolicy::AllowDuplicate)
                .build(),
        )
        .await
        .context("starting project flag run apply workflow")?;
    Ok(())
}

/// Reconciles every project in a run's frozen project list.
///
/// Each project is reconciled by a child workflow, which schedules review
/// outcomes with their normal delay; this workflow never applies outcomes
/// immediately.
#[workflow]
#[derive(Default)]
pub struct ApplyProjectFlagRunWorkflow;

#[workflow_methods]
impl ApplyProjectFlagRunWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        mut input: ApplyRunInput,
    ) -> WorkflowResult<()> {
        for _ in 0..BATCHES_PER_EXECUTION {
            let projects = ctx
                .execute_activity(
                    ApplyRunActivities::load_batch,
                    ApplyBatchInput {
                        id: input.id,
                        offset: input.offset,
                    },
                    super::activity_options(
                        LOAD_BATCH_TIMEOUT,
                        super::ACTIVITY_HEARTBEAT_TIMEOUT,
                        super::ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
            let Some(projects) = projects else {
                return finish(input.failed_projects, input.id);
            };
            for chunk in projects.chunks(CONCURRENCY) {
                let results = {
                    let ctx: &WorkflowContext<Self> = ctx;
                    temporalio_sdk::workflows::join_all(
                        chunk.iter().copied().map(|project_id| {
                            reconcile_project(ctx, input.id, project_id)
                        }),
                    )
                    .await
                };
                for (project_id, result) in chunk.iter().copied().zip(results) {
                    match result {
                        Ok(()) => {}
                        Err(WorkflowTermination::Failed(failure)) => {
                            input.failed_projects.push(ApplyRunFailure {
                                project_id,
                                error: failure.to_string(),
                            });
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
            input.offset += BATCH_SIZE;
        }
        ctx.continue_as_new(input, ContinueAsNewOptions::default())?;
        Ok(())
    }
}

fn finish(
    failed_projects: Vec<ApplyRunFailure>,
    run_id: DBProjectFlagRunId,
) -> WorkflowResult<()> {
    if failed_projects.is_empty() {
        return Ok(());
    }
    let failures = failed_projects
        .iter()
        .map(|failure| format!("{}: {}", failure.project_id, failure.error))
        .collect::<Vec<_>>()
        .join("; ");
    Err(ApplicationFailure::non_retryable(anyhow!(
        "project flag run `{}` apply failed for projects: {failures}",
        ProjectFlagRunId::from(run_id)
    ))
    .into())
}

async fn reconcile_project(
    ctx: &WorkflowContext<ApplyProjectFlagRunWorkflow>,
    run_id: DBProjectFlagRunId,
    project_id: ProjectId,
) -> WorkflowResult<()> {
    let child = ctx
        .start_child_workflow(
            ReconcileProjectFlagsWorkflow::run,
            project_id,
            ChildWorkflowOptions::workflow_id(format!(
                "project-flag-run-apply:{}:{}",
                ProjectFlagRunId::from(run_id),
                project_id
            )),
        )
        .await?;
    child.result().await?;
    Ok(())
}

pub struct ApplyRunActivities {
    pub pool: PgPool,
}

#[activities]
impl ApplyRunActivities {
    #[activity]
    pub async fn load_batch(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ApplyBatchInput,
    ) -> Result<Option<Vec<ProjectId>>, ActivityError> {
        if ctx.is_cancelled() {
            return Err(ActivityError::cancelled());
        }
        let loading_batch =
            heartbeat::Progress::new(heartbeat::Stage::LoadingBatch)
                .with_position(0, BATCH_SIZE as usize)
                .with_offset(input.offset)
                .with_detail("loading batch project ids");
        heartbeat::record(&ctx, loading_batch.clone()).await?;
        let (ruleset_id, projects) = heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || loading_batch.clone(),
            DBProjectFlagRun::batch(
                input.id,
                input.offset,
                BATCH_SIZE,
                &self.pool,
            ),
        )
        .await?
        .ok_or_else(run_deleted)?;
        if projects.is_empty() {
            return Ok(None);
        }
        let project_ids = projects
            .into_iter()
            .map(ProjectId::from)
            .collect::<Vec<_>>();
        heartbeat::record(
            &ctx,
            heartbeat::Progress::new(heartbeat::Stage::LoadingBatch)
                .with_position(project_ids.len(), BATCH_SIZE as usize)
                .with_offset(input.offset)
                .with_ruleset_id(ruleset_id)
                .with_projects(project_ids.iter().copied())
                .with_detail("loaded batch project ids"),
        )
        .await?;
        Ok(Some(project_ids))
    }
}
