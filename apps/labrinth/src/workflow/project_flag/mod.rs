pub mod ai_scan;
pub(crate) mod apply;
pub(crate) mod approve;
pub(crate) mod heartbeat;
pub(crate) mod image_scan;
mod model_scan;
pub mod run;
pub(crate) mod run_rules;
pub(crate) mod scan_cache;
pub(crate) mod text_scan;

use image_scan::{
    ImageScanInput, ImageScanResult, image_scan_activity_error, scan_image,
};
use model_scan::ModelScanner;
use text_scan::{ProjectTextScan, TextScanInput, TextScanResult};

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use temporalio_client::{
    WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::{
    ActivityOptions, SyncWorkflowContext, WorkerOptions, WorkflowContext,
    WorkflowResult,
    activities::{ActivityContext, ActivityError},
};

use crate::database::PgPool;
use crate::env::ProjectFlags;
use crate::file_hosting::FileHost;
use crate::models::v3::ids::ProjectId;
use crate::util::temporal::TemporalClient;
use xredis::RedisPool;

pub const PROJECT_FLAG_TASK_QUEUE: &str = "project-flags";

/// Attempts per activity before its workflow fails.
///
/// Workflows are not retried after failing, so state is recomputed the next
/// time the workflow is started.
pub(crate) const ACTIVITY_ATTEMPTS: u32 = 5;

/// Start-to-close timeout for activities which do a bounded amount of work.
pub(crate) const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(60);

/// Heartbeat timeout for activities which do a bounded amount of work.
pub(crate) const ACTIVITY_HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(45);

/// Start-to-close timeout for activities which evaluate rules.
pub(crate) const LONG_ACTIVITY_TIMEOUT: Duration = Duration::from_secs(600);

/// Heartbeat timeout for activities which scan files and evaluate rules.
pub(crate) const LONG_ACTIVITY_HEARTBEAT_TIMEOUT: Duration =
    Duration::from_secs(300);

/// Activity options which give up after `maximum_attempts` attempts.
pub(crate) fn activity_options(
    start_to_close: Duration,
    heartbeat_timeout: Duration,
    maximum_attempts: u32,
) -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(start_to_close)
        .heartbeat_timeout(heartbeat_timeout)
        .retry_policy(
            temporalio_common::RetryPolicy::builder()
                .maximum_attempts(maximum_attempts)
                .build(),
        )
        .build()
}

pub fn project_flag_worker_options(
    config: ProjectFlags,
    pool: PgPool,
    redis: RedisPool,
    file_host: Arc<dyn FileHost>,
    kafka: actix_web::web::Data<crate::util::kafka::KafkaClientState>,
) -> Result<WorkerOptions> {
    let engine =
        crate::queue::moderation::project_flag::ProjectFlagEngine::new(
            pool.clone().into(),
            redis.clone(),
            file_host.clone(),
            config.clone(),
        )
        .map_err(|error| anyhow::anyhow!("{error:#}"))?;
    Ok(WorkerOptions::new(PROJECT_FLAG_TASK_QUEUE)
        .register_workflow::<run::ProjectFlagRunWorkflow>()
        .context("registering project flag run workflow")?
        .register_workflow::<run::ProjectFlagRunBatchWorkflow>()
        .context("registering project flag run batch workflow")?
        .register_workflow::<apply::ApplyProjectFlagRunWorkflow>()
        .context("registering project flag run apply workflow")?
        .register_activities(run::RunActivities {
            pool: pool.clone(),
            engine: engine.clone(),
        })
        .register_activities(apply::ApplyRunActivities { pool: pool.clone() })
        .register_workflow::<ReconcileProjectFlagsWorkflow>()
        .context("registering project flag reconciliation workflow")?
        .register_workflow::<ai_scan::ProjectFlagAiScanWorkflow>()
        .context("registering project flag AI scan workflow")?
        .register_workflow::<approve::ApplyScheduledOutcomeWorkflow>()
        .context("registering scheduled outcome workflow")?
        .register_activities(approve::ScheduledOutcomeActivities {
            config: config.clone(),
            kafka: kafka.clone(),
            pool: pool.clone(),
            redis: redis.clone(),
        })
        .register_activities(ProjectFlagActivities {
            scanner: ModelScanner::new(config, redis.clone(), file_host),
            redis,
            pool,
            engine,
            kafka,
        })
        .build())
}

/// Starts reconciliation or notifies the active workflow that the project changed.
pub async fn reconcile_project_flags(
    temporal: &TemporalClient,
    project_id: ProjectId,
) -> Result<()> {
    reconcile_project_review_state(temporal, project_id, true).await
}

pub(crate) async fn reconcile_project_review_state(
    temporal: &TemporalClient,
    project_id: ProjectId,
    in_review: bool,
) -> Result<()> {
    if !in_review {
        return Ok(());
    }
    temporal
        .client
        .signal_with_start_workflow(
            ReconcileProjectFlagsWorkflow::run,
            project_id,
            ReconcileProjectFlagsWorkflow::project_changed,
            (),
            WorkflowStartOptions::new(
                PROJECT_FLAG_TASK_QUEUE,
                format!("reconcile-project-flags:{project_id}"),
            )
            .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
            .id_reuse_policy(WorkflowIdReusePolicy::AllowDuplicate)
            .build(),
        )
        .await
        .context("starting project flag reconciliation workflow")?;

    Ok(())
}

#[workflow]
#[derive(Default)]
pub struct ReconcileProjectFlagsWorkflow {
    needs_reconcile: bool,
}

#[workflow_methods]
impl ReconcileProjectFlagsWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        project_id: ProjectId,
    ) -> WorkflowResult<()> {
        loop {
            ctx.state_mut(|state| state.needs_reconcile = false);
            let in_review = ctx
                .execute_activity(
                    ProjectFlagActivities::project_in_review,
                    project_id,
                    activity_options(
                        ACTIVITY_TIMEOUT,
                        ACTIVITY_HEARTBEAT_TIMEOUT,
                        ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
            if !in_review {
                return Ok(());
            }
            let ruleset_id = ctx
                .execute_activity(
                    ProjectFlagActivities::deployed_ruleset,
                    (),
                    activity_options(
                        ACTIVITY_TIMEOUT,
                        ACTIVITY_HEARTBEAT_TIMEOUT,
                        ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
            let input = ReconcileRulesInput {
                project_id,
                ruleset_id,
                outcome_due: false,
            };
            let (images, text) = temporalio_sdk::workflows::join!(
                image_scan::scan_project_images(
                    ctx,
                    project_id,
                    ACTIVITY_ATTEMPTS,
                ),
                text_scan::scan_project_text(
                    ctx,
                    input.clone(),
                    ACTIVITY_ATTEMPTS,
                ),
            );
            if ctx.state(|state| state.needs_reconcile) {
                continue;
            }
            images?;
            text?;

            let applied = ctx
                .execute_activity(
                    ProjectFlagActivities::evaluate_and_apply_rules,
                    input.clone(),
                    activity_options(
                        LONG_ACTIVITY_TIMEOUT,
                        LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                        ACTIVITY_ATTEMPTS,
                    ),
                )
                .await?;
            if !applied {
                continue;
            }

            if ctx.state(|state| state.needs_reconcile) {
                continue;
            }
            ctx.execute_activity(
                approve::ScheduledOutcomeActivities::schedule_outcome,
                input,
                activity_options(
                    ACTIVITY_TIMEOUT,
                    ACTIVITY_HEARTBEAT_TIMEOUT,
                    ACTIVITY_ATTEMPTS,
                ),
            )
            .await?;
            if !ctx.state(|state| state.needs_reconcile) {
                return Ok(());
            }
        }
    }

    #[signal]
    pub fn project_changed(&mut self, _ctx: &mut SyncWorkflowContext<Self>) {
        self.needs_reconcile = true;
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReconcileRulesInput {
    project_id: ProjectId,
    ruleset_id: Option<uuid::Uuid>,
    #[serde(default)]
    outcome_due: bool,
}

impl ReconcileRulesInput {
    fn project_id(&self) -> ProjectId {
        self.project_id
    }

    fn ruleset_id(&self) -> Option<uuid::Uuid> {
        self.ruleset_id
    }
}

/// Reads the primary database so queued automatic work never trusts cached review state.
async fn project_in_review(
    pool: &PgPool,
    project_id: ProjectId,
) -> Result<bool> {
    let id = crate::database::models::DBProjectId::from(project_id);
    let in_review = sqlx::query_scalar!(
        r#"SELECT in_review FROM mods WHERE id = $1"#,
        id.0,
    )
    .fetch_optional(pool)
    .await
    .context("checking project review state for automatic reconciliation")?;
    Ok(in_review == Some(true))
}

#[cfg(test)]
mod review_state_tests {
    use super::*;
    use crate::{
        database::models::DBProjectId,
        test::{
            api_v3::ApiV3,
            environment::{TestEnvironment, with_test_environment},
        },
    };

    #[actix_rt::test]
    async fn automatic_reconciliation_requires_current_review_membership() {
        with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
            let project_id = env.dummy.project_alpha.project_id_parsed;
            let id = DBProjectId::from(project_id);
            for in_review in [false, true, false, true] {
                sqlx::query!(
                    r#"UPDATE mods SET in_review = $2 WHERE id = $1"#,
                    id.0,
                    in_review,
                )
                .execute(&env.db.pool)
                .await
                .unwrap();
                assert_eq!(
                    project_in_review(&env.db.pool, project_id).await.unwrap(),
                    in_review,
                );
            }
            assert!(
                !project_in_review(&env.db.pool, DBProjectId(0).into())
                    .await
                    .unwrap()
            );
        })
        .await;
    }
}

pub struct ProjectFlagActivities {
    pub redis: RedisPool,
    pub scanner: ModelScanner,
    pub pool: PgPool,
    pub engine: crate::queue::moderation::project_flag::ProjectFlagEngine,
    pub kafka: actix_web::web::Data<crate::util::kafka::KafkaClientState>,
}

#[activities]
impl ProjectFlagActivities {
    #[activity]
    pub async fn project_in_review(
        self: Arc<Self>,
        ctx: ActivityContext,
        project_id: ProjectId,
    ) -> Result<bool, ActivityError> {
        let checking = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(project_id)
            .with_detail("checking project review status");
        heartbeat::record(&ctx, checking.clone()).await?;
        Ok(heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || checking.clone(),
            project_in_review(&self.pool, project_id),
        )
        .await?)
    }

    #[activity]
    pub async fn deployed_ruleset(
        self: Arc<Self>,
        ctx: ActivityContext,
        _input: (),
    ) -> Result<Option<uuid::Uuid>, ActivityError> {
        let loading = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_detail("loading deployed ruleset");
        heartbeat::record(&ctx, loading.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || loading.clone(),
            sqlx::query_scalar!(
                r#"SELECT ruleset_id FROM project_flags_deployed WHERE singleton"#
            )
            .fetch_optional(&self.pool),
        )
        .await
        .map_err(|error| ActivityError::from(anyhow::anyhow!(error)))
    }

    #[activity]
    pub async fn evaluate_and_apply_rules(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ReconcileRulesInput,
    ) -> Result<bool, ActivityError> {
        heartbeat::record(
            &ctx,
            heartbeat::Progress::new(heartbeat::Stage::Starting)
                .with_project(input.project_id())
                .with_detail("evaluating project flag rules"),
        )
        .await?;
        match run_rules::reconcile_rules(
            &self.engine,
            &self.pool,
            input.project_id().into(),
            input.ruleset_id(),
            input.outcome_due,
            &ctx,
        )
        .await
        {
            Ok(()) => {
                let publishing =
                    heartbeat::Progress::new(heartbeat::Stage::Publishing)
                        .with_project(input.project_id())
                        .with_detail("publishing search update");
                heartbeat::record(&ctx, publishing.clone()).await?;
                heartbeat::keepalive(
                    &ctx,
                    heartbeat::LONG_HEARTBEAT_INTERVAL,
                    || publishing.clone(),
                    crate::routes::v3::projects::mutation::publish_automatic_review_search_update(
                        input.project_id().into(),
                        &self.pool,
                        &self.redis,
                        self.kafka.clone(),
                    ),
                )
                .await
                .map_err(ActivityError::from)?;
                Ok(true)
            }
            Err(error)
                if error.is::<run_rules::ReconciliationInputsChanged>() =>
            {
                Ok(false)
            }
            Err(error) => {
                Err(ActivityError::from(anyhow::anyhow!("{error:#}")))
            }
        }
    }

    #[activity]
    pub async fn scan_image(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ImageScanInput,
    ) -> Result<ImageScanResult, ActivityError> {
        let starting = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(input.project_id)
            .with_file(input.url.as_str())
            .with_detail("checking project images");
        heartbeat::record(&ctx, starting.clone()).await?;
        let images = heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || starting.clone(),
            image_scan::project_images(&self.pool, input.project_id),
        )
        .await?;
        if !images.iter().any(|image| image.url == input.url) {
            return Ok(ImageScanResult::default());
        }
        scan_image(&self.scanner, &self.pool, &ctx, input)
            .await
            .map_err(image_scan_activity_error)
    }

    #[activity]
    pub async fn project_text(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ReconcileRulesInput,
    ) -> Result<Option<ProjectTextScan>, ActivityError> {
        let starting = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(input.project_id())
            .with_detail("loading project decision text");
        heartbeat::record(&ctx, starting.clone()).await?;
        if self.scanner.decision_model_version()?.is_none() {
            return Ok(None);
        }
        Ok(heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || starting.clone(),
            text_scan::project_text(&self.pool, &self.redis, input),
        )
        .await?)
    }

    #[activity]
    pub async fn scan_text(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: TextScanInput,
    ) -> Result<Option<Vec<TextScanResult>>, ActivityError> {
        let checking = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(input.project_id)
            .with_detail("checking text scan input");
        heartbeat::record(&ctx, checking.clone()).await?;
        if !heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || checking.clone(),
            text_scan::text_input_is_current(&self.pool, &self.redis, &input),
        )
        .await?
        {
            return Ok(None);
        }
        heartbeat::record(
            &ctx,
            heartbeat::Progress::new(heartbeat::Stage::ScanningQuestion)
                .with_project(input.project_id)
                .with_position(0, input.questions.len())
                .with_detail("scanning text decision questions"),
        )
        .await?;
        text_scan::scan_text(&self.scanner, &self.pool, &ctx, input)
            .await
            .map_err(image_scan_activity_error)
    }

    /// Answers decision questions about the project's current text, caching
    /// each answer.
    #[activity]
    pub async fn scan_questions(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ai_scan::AiScanInput,
    ) -> Result<(), ActivityError> {
        let loading = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(input.project_id)
            .with_detail("loading project decision text");
        heartbeat::record(&ctx, loading.clone()).await?;
        let Some(content) = heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || loading.clone(),
            text_scan::load_project_text(
                &self.pool,
                &self.redis,
                input.project_id,
            ),
        )
        .await?
        else {
            return Ok(());
        };
        heartbeat::record(
            &ctx,
            heartbeat::Progress::new(heartbeat::Stage::ScanningQuestion)
                .with_project(input.project_id)
                .with_position(0, input.questions.len())
                .with_detail("answering decision questions"),
        )
        .await?;
        text_scan::scan_questions(
            &self.scanner,
            &self.pool,
            &ctx,
            input.project_id,
            &content,
            &input.questions,
        )
        .await
        .map_err(image_scan_activity_error)?;
        Ok(())
    }

    #[activity]
    pub async fn project_images(
        self: Arc<Self>,
        ctx: ActivityContext,
        project_id: ProjectId,
    ) -> Result<Vec<ImageScanInput>, ActivityError> {
        let loading = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(project_id)
            .with_detail("loading project images");
        heartbeat::record(&ctx, loading.clone()).await?;
        Ok(heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || loading.clone(),
            image_scan::project_images(&self.pool, project_id),
        )
        .await?)
    }
}
