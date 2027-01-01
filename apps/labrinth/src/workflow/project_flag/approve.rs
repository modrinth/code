//! Scheduled review outcomes: delayed automatic approvals and withholds.
//!
//! The schedule lives in `project_scheduled_outcomes`, one row per project
//! review. A row belongs to the review identified by `mods.queued`; rows from
//! earlier reviews are ignored and eventually garbage collected, so leaving or
//! re-entering review needs no extra bookkeeping.
//!
//! Reconciliation records which outcome a review is heading for; it never
//! applies one. Projects in technical review never head for or receive an
//! outcome, and their deadline restarts once they leave technical review.
//! [`start_due_outcomes`] runs periodically as part of the
//! `release-scheduled` background task. It starts an
//! [`ApplyScheduledOutcomeWorkflow`] for each row whose deadline has passed,
//! which rescans the project and applies the outcome the rescan produces.
//! Workflow IDs are per project, so a row whose workflow is still running is
//! not started twice, and a row which is still due after its workflow finished
//! is retried on the next run.

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use temporalio_client::{
    WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_macros::{activities, workflow, workflow_methods};
use temporalio_sdk::{
    WorkflowContext, WorkflowResult,
    activities::{ActivityContext, ActivityError},
};
use xredis::RedisPool;

use super::{
    ACTIVITY_HEARTBEAT_TIMEOUT, LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
    PROJECT_FLAG_TASK_QUEUE, ProjectFlagActivities, ReconcileRulesInput,
    heartbeat, image_scan, text_scan,
};
use crate::{
    database::{PgPool, PgTransaction, ReadOnlyPgPool, models::DBProjectId},
    env::ProjectFlags,
    models::v3::ids::ProjectId,
    util::temporal::TemporalClient,
};

/// Review outcome a project is scheduled to receive automatically.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledOutcome {
    Approved,
    Withheld,
    Rejected,
}

impl ScheduledOutcome {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Withheld => "withheld",
            Self::Rejected => "rejected",
        }
    }

    pub(crate) fn from_db(value: &str) -> Option<Self> {
        match value {
            "approved" => Some(Self::Approved),
            "withheld" => Some(Self::Withheld),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SchedulePhase {
    /// A moderator cancelled scheduled outcomes for this review.
    Blocked,
    /// The project is not heading for any automatic outcome.
    Unscheduled,
    /// Waiting for the deadline.
    Waiting,
    /// The deadline passed; the outcome is applied by the next
    /// `release-scheduled` run.
    Due,
}

/// Scheduled outcome state of a project's current review.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct OutcomeSchedule {
    pub project_id: ProjectId,
    pub blocked: bool,
    pub outcome: Option<ScheduledOutcome>,
    pub deadline: Option<DateTime<Utc>>,
    pub phase: SchedulePhase,
}

impl OutcomeSchedule {
    fn new(
        project_id: i64,
        outcome: Option<&str>,
        blocked: bool,
        scheduled_for: Option<DateTime<Utc>>,
    ) -> Self {
        let outcome = outcome.and_then(ScheduledOutcome::from_db);
        let phase = if blocked {
            SchedulePhase::Blocked
        } else if outcome.is_none() {
            SchedulePhase::Unscheduled
        } else if scheduled_for.is_some_and(|deadline| deadline <= Utc::now()) {
            SchedulePhase::Due
        } else {
            SchedulePhase::Waiting
        };
        Self {
            project_id: DBProjectId(project_id).into(),
            blocked,
            outcome,
            deadline: scheduled_for,
            phase,
        }
    }
}

/// Reads the scheduled outcome of a project's current review.
pub async fn status(
    project_id: DBProjectId,
    pool: &ReadOnlyPgPool,
) -> Result<Option<OutcomeSchedule>> {
    let row = sqlx::query!(
        r#"
        SELECT s.project_id, s.outcome, s.blocked, s.scheduled_for
        FROM project_scheduled_outcomes s
        JOIN mods m ON m.id = s.project_id
        WHERE s.project_id = $1
            AND m.in_review
            AND s.queued IS NOT DISTINCT FROM m.queued
        "#,
        project_id.0,
    )
    .fetch_optional(&**pool)
    .await
    .context("fetching project scheduled outcome")?;
    Ok(row.map(|row| {
        OutcomeSchedule::new(
            row.project_id,
            row.outcome.as_deref(),
            row.blocked,
            row.scheduled_for,
        )
    }))
}

/// Lists the scheduled outcome of every project in review which has one.
pub async fn list(pool: &ReadOnlyPgPool) -> Result<Vec<OutcomeSchedule>> {
    let rows = sqlx::query!(
        r#"
        SELECT s.project_id, s.outcome, s.blocked, s.scheduled_for
        FROM project_scheduled_outcomes s
        JOIN mods m ON m.id = s.project_id
        WHERE m.in_review AND s.queued IS NOT DISTINCT FROM m.queued
        ORDER BY s.scheduled_for NULLS LAST, s.project_id
        "#,
    )
    .fetch_all(&**pool)
    .await
    .context("listing project scheduled outcomes")?;
    Ok(rows
        .into_iter()
        .map(|row| {
            OutcomeSchedule::new(
                row.project_id,
                row.outcome.as_deref(),
                row.blocked,
                row.scheduled_for,
            )
        })
        .collect())
}

/// The current review's schedule row, locked for update.
struct CurrentSchedule {
    queued: Option<DateTime<Utc>>,
    outcome: Option<ScheduledOutcome>,
    blocked: bool,
    scheduled_for: Option<DateTime<Utc>>,
}

/// Locks the project's schedule row, treating rows from earlier reviews as
/// absent.
///
/// The caller must hold the project's `mods` row lock.
async fn lock_current(
    project_id: DBProjectId,
    transaction: &mut PgTransaction<'_>,
) -> Result<CurrentSchedule> {
    let queued = sqlx::query_scalar!(
        r#"SELECT queued FROM mods WHERE id = $1"#,
        project_id.0,
    )
    .fetch_one(&mut *transaction)
    .await
    .context("fetching project review start")?;
    let row = sqlx::query!(
        r#"
        SELECT queued, outcome, blocked, scheduled_for
        FROM project_scheduled_outcomes
        WHERE project_id = $1
        FOR UPDATE
        "#,
        project_id.0,
    )
    .fetch_optional(&mut *transaction)
    .await
    .context("locking project scheduled outcome")?
    .filter(|row| row.queued == queued);
    Ok(match row {
        Some(row) => CurrentSchedule {
            queued,
            outcome: row.outcome.as_deref().and_then(ScheduledOutcome::from_db),
            blocked: row.blocked,
            scheduled_for: row.scheduled_for,
        },
        None => CurrentSchedule {
            queued,
            outcome: None,
            blocked: false,
            scheduled_for: None,
        },
    })
}

async fn save(
    project_id: DBProjectId,
    schedule: &CurrentSchedule,
    transaction: &mut PgTransaction<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO project_scheduled_outcomes
            (project_id, queued, outcome, blocked, scheduled_for)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (project_id) DO UPDATE
        SET queued = EXCLUDED.queued,
            outcome = EXCLUDED.outcome,
            blocked = EXCLUDED.blocked,
            scheduled_for = EXCLUDED.scheduled_for
        "#,
        project_id.0,
        schedule.queued,
        schedule.outcome.map(ScheduledOutcome::as_str),
        schedule.blocked,
        schedule.scheduled_for,
    )
    .execute(&mut *transaction)
    .await
    .context("saving project scheduled outcome")?;
    Ok(())
}

/// Records which outcome the project in review is currently heading for.
///
/// The first time a review heads for an outcome, a deadline is sampled from
/// the configured delay range; it is kept if the outcome changes or the
/// project temporarily heads for none. Returns the deadline if the outcome
/// changed to a new one, so the caller can record it in project history.
///
/// The caller must hold the project's `mods` row lock, and the project must be
/// in review.
pub(crate) async fn record_outcome(
    project_id: DBProjectId,
    outcome: Option<ScheduledOutcome>,
    config: &ProjectFlags,
    transaction: &mut PgTransaction<'_>,
) -> Result<Option<DateTime<Utc>>> {
    let mut schedule = lock_current(project_id, transaction).await?;
    if schedule.blocked || schedule.outcome == outcome {
        return Ok(None);
    }
    schedule.outcome = outcome;
    let deadline = match outcome {
        Some(_) => {
            let deadline = match schedule.scheduled_for {
                Some(deadline) => deadline,
                None => Utc::now() + sample_outcome_delay(config)?,
            };
            schedule.scheduled_for = Some(deadline);
            Some(deadline)
        }
        None => None,
    };
    save(project_id, &schedule, transaction).await?;
    Ok(deadline)
}

/// Clears the scheduled outcomes and deadlines of projects in technical
/// review, so a fresh deadline is sampled once they leave technical review.
///
/// The caller must hold the projects' `mods` row locks.
pub(crate) async fn clear_for_technical_review(
    project_ids: &[DBProjectId],
    transaction: &mut PgTransaction<'_>,
) -> Result<()> {
    sqlx::query!(
        r#"
        UPDATE project_scheduled_outcomes
        SET outcome = NULL, scheduled_for = NULL
        WHERE project_id = ANY($1)
            AND (outcome IS NOT NULL OR scheduled_for IS NOT NULL)
        "#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .execute(&mut *transaction)
    .await
    .context("clearing scheduled outcomes in technical review")?;
    Ok(())
}

/// Blocks scheduled outcomes for the rest of the project's current review.
///
/// Returns `false` if they were already blocked. The caller must hold the
/// project's `mods` row lock, and the project must be in review.
pub(crate) async fn block(
    project_id: DBProjectId,
    transaction: &mut PgTransaction<'_>,
) -> Result<(bool, OutcomeSchedule)> {
    let mut schedule = lock_current(project_id, transaction).await?;
    let newly_blocked = !schedule.blocked;
    schedule.blocked = true;
    schedule.outcome = None;
    schedule.scheduled_for = None;
    save(project_id, &schedule, transaction).await?;
    Ok((
        newly_blocked,
        OutcomeSchedule::new(project_id.0, None, true, None),
    ))
}

/// Whether the project's current review is due for its scheduled outcome.
///
/// The outcome applied is the one the due rescan produces, which may differ
/// from the one recorded before the rescan. The caller must hold the
/// project's `mods` row lock.
pub(crate) async fn outcome_due(
    project_id: DBProjectId,
    transaction: &mut PgTransaction<'_>,
) -> Result<bool> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM project_scheduled_outcomes s
            JOIN mods m ON m.id = s.project_id
            WHERE s.project_id = $1
                AND m.in_review
                AND s.queued IS NOT DISTINCT FROM m.queued
                AND s.outcome IS NOT NULL
                AND NOT s.blocked
                AND s.scheduled_for <= NOW()
                AND NOT EXISTS(
                    SELECT 1 FROM delphi_tech_review_queue q
                    WHERE q.project_id = s.project_id
                )
        ) AS "due!"
        "#,
        project_id.0,
    )
    .fetch_one(&mut *transaction)
    .await
    .context("checking project scheduled outcome deadline")
}

/// Starts a workflow for each project whose scheduled outcome is due.
///
/// Safe to run concurrently and repeatedly: workflow IDs are per project, so
/// starting a project whose workflow is still running does nothing.
pub async fn start_due_outcomes(
    temporal: &TemporalClient,
    pool: &PgPool,
) -> Result<()> {
    delete_stale(pool).await?;
    let due = sqlx::query_scalar!(
        r#"
        SELECT s.project_id
        FROM project_scheduled_outcomes s
        JOIN mods m ON m.id = s.project_id
        WHERE s.outcome IS NOT NULL
            AND NOT s.blocked
            AND s.scheduled_for <= NOW()
            AND m.in_review
            AND s.queued IS NOT DISTINCT FROM m.queued
            AND NOT EXISTS(
                SELECT 1 FROM delphi_tech_review_queue q
                WHERE q.project_id = s.project_id
            )
        ORDER BY s.scheduled_for
        "#,
    )
    .fetch_all(pool)
    .await
    .context("fetching due project scheduled outcomes")?;
    for project_id in due {
        let project_id = ProjectId::from(DBProjectId(project_id));
        let started = temporal
            .client
            .start_workflow(
                ApplyScheduledOutcomeWorkflow::run,
                project_id,
                WorkflowStartOptions::new(
                    PROJECT_FLAG_TASK_QUEUE,
                    format!("apply-scheduled-outcome:{project_id}"),
                )
                .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
                .id_reuse_policy(WorkflowIdReusePolicy::AllowDuplicate)
                .build(),
            )
            .await;
        if let Err(error) = started {
            tracing::warn!(
                "failed to start scheduled outcome for project {project_id}: {error:#}"
            );
        }
    }
    Ok(())
}

/// Deletes schedule rows of projects which left review or started a new one.
async fn delete_stale(pool: &PgPool) -> Result<()> {
    sqlx::query!(
        r#"
        DELETE FROM project_scheduled_outcomes s
        USING mods m
        WHERE m.id = s.project_id
            AND (NOT m.in_review OR s.queued IS DISTINCT FROM m.queued)
        "#,
    )
    .execute(pool)
    .await
    .context("deleting stale project scheduled outcomes")?;
    Ok(())
}

/// Activities of [`ApplyScheduledOutcomeWorkflow`] are never retried, since
/// [`start_due_outcomes`] starts the workflow again while the outcome is due.
const OUTCOME_ACTIVITY_ATTEMPTS: u32 = 1;

/// Rescans a project whose scheduled outcome is due, and applies the outcome
/// the rescan produces.
#[workflow]
#[derive(Default)]
pub struct ApplyScheduledOutcomeWorkflow;

#[workflow_methods]
impl ApplyScheduledOutcomeWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        project_id: ProjectId,
    ) -> WorkflowResult<()> {
        let ruleset_id = ctx
            .execute_activity(
                ProjectFlagActivities::deployed_ruleset,
                (),
                super::activity_options(
                    super::ACTIVITY_TIMEOUT,
                    ACTIVITY_HEARTBEAT_TIMEOUT,
                    OUTCOME_ACTIVITY_ATTEMPTS,
                ),
            )
            .await?;
        let input = ReconcileRulesInput {
            project_id,
            ruleset_id,
            outcome_due: true,
        };
        let (images, text) = temporalio_sdk::workflows::join!(
            image_scan::scan_project_images(
                ctx,
                project_id,
                OUTCOME_ACTIVITY_ATTEMPTS,
            ),
            text_scan::scan_project_text(
                ctx,
                input.clone(),
                OUTCOME_ACTIVITY_ATTEMPTS,
            ),
        );
        images?;
        text?;
        let applied = ctx
            .execute_activity(
                ProjectFlagActivities::evaluate_and_apply_rules,
                input.clone(),
                super::activity_options(
                    super::LONG_ACTIVITY_TIMEOUT,
                    LONG_ACTIVITY_HEARTBEAT_TIMEOUT,
                    OUTCOME_ACTIVITY_ATTEMPTS,
                ),
            )
            .await?;
        if applied {
            ctx.execute_activity(
                ScheduledOutcomeActivities::schedule_outcome,
                input,
                super::activity_options(
                    super::ACTIVITY_TIMEOUT,
                    ACTIVITY_HEARTBEAT_TIMEOUT,
                    OUTCOME_ACTIVITY_ATTEMPTS,
                ),
            )
            .await?;
        }
        Ok(())
    }
}

pub struct ScheduledOutcomeActivities {
    pub config: ProjectFlags,
    pub pool: PgPool,
    pub redis: RedisPool,
    pub kafka: actix_web::web::Data<crate::util::kafka::KafkaClientState>,
}

#[activities]
impl ScheduledOutcomeActivities {
    /// Records which outcome the project is heading for after its rules were
    /// applied. When due and no ruleset is deployed, approves the project
    /// instead if it passes automatic approval checks (deployed rules apply
    /// outcomes themselves).
    #[activity]
    pub async fn schedule_outcome(
        self: Arc<Self>,
        ctx: ActivityContext,
        input: ReconcileRulesInput,
    ) -> Result<(), ActivityError> {
        let scheduling = heartbeat::Progress::new(heartbeat::Stage::Starting)
            .with_project(input.project_id)
            .with_detail("recording scheduled outcome");
        heartbeat::record(&ctx, scheduling.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || scheduling.clone(),
            crate::routes::v3::projects::mutation::update_scheduled_outcome(
                input.project_id.into(),
                &self.pool,
                &self.redis,
                &self.config,
                input.outcome_due && input.ruleset_id.is_none(),
            ),
        )
        .await
        .map_err(ActivityError::from)?;
        let publishing = heartbeat::Progress::new(heartbeat::Stage::Publishing)
            .with_project(input.project_id)
            .with_detail("publishing search update");
        heartbeat::record(&ctx, publishing.clone()).await?;
        heartbeat::keepalive(
            &ctx,
            heartbeat::LONG_HEARTBEAT_INTERVAL,
            || publishing.clone(),
            crate::routes::v3::projects::mutation::publish_automatic_review_search_update(
                input.project_id.into(),
                &self.pool,
                &self.redis,
                self.kafka.clone(),
            ),
        )
        .await
        .map_err(ActivityError::from)?;
        Ok(())
    }
}

fn sample_outcome_delay(config: &ProjectFlags) -> Result<Duration> {
    use rand::RngExt;
    let min = config.scheduled_outcome_min_delay.as_secs();
    let max = config.scheduled_outcome_max_delay.as_secs();
    anyhow::ensure!(
        min <= max,
        "scheduled outcome minimum delay exceeds maximum delay"
    );
    Ok(Duration::from_secs(rand::rng().random_range(min..=max)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_prefers_blocked_then_unscheduled_then_deadline() {
        let past = Some(Utc::now() - chrono::Duration::minutes(1));
        let future = Some(Utc::now() + chrono::Duration::hours(1));
        let phase = |outcome, blocked, deadline| {
            OutcomeSchedule::new(1, outcome, blocked, deadline).phase
        };
        assert_eq!(phase(Some("approved"), true, past), SchedulePhase::Blocked);
        assert_eq!(phase(None, false, past), SchedulePhase::Unscheduled);
        assert_eq!(phase(Some("withheld"), false, past), SchedulePhase::Due);
        assert_eq!(
            phase(Some("approved"), false, future),
            SchedulePhase::Waiting
        );
    }

    #[test]
    fn outcome_round_trips_through_database_text() {
        for outcome in [
            ScheduledOutcome::Approved,
            ScheduledOutcome::Withheld,
            ScheduledOutcome::Rejected,
        ] {
            assert_eq!(
                ScheduledOutcome::from_db(outcome.as_str()),
                Some(outcome)
            );
        }
        assert_eq!(ScheduledOutcome::from_db("never_reviewed"), None);
    }

    #[test]
    fn invalid_delay_range_is_rejected() {
        let config = ProjectFlags {
            scheduled_outcome_min_delay: Duration::from_secs(2),
            scheduled_outcome_max_delay: Duration::from_secs(1),
            ..ProjectFlags::default()
        };
        assert!(sample_outcome_delay(&config).is_err());
    }

    #[test]
    fn sampled_delay_respects_inclusive_bounds() {
        for (min, max) in [(0, 0), (7, 7), (0, 1), (7, 19)] {
            let config = ProjectFlags {
                scheduled_outcome_min_delay: Duration::from_secs(min),
                scheduled_outcome_max_delay: Duration::from_secs(max),
                ..ProjectFlags::default()
            };
            for _ in 0..256 {
                let delay = sample_outcome_delay(&config).unwrap();
                assert!(delay >= Duration::from_secs(min));
                assert!(delay <= Duration::from_secs(max));
            }
        }
    }
}
