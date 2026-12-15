use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::database::ReadOnlyPgPool;
use crate::database::models::project_flag_item::{
    DBProjectFlagRun, DBProjectFlagRunResult, ProjectFlagRunCounts,
    ProjectFlagRunExportResult, ProjectFlagRunSummary, ProjectFlagRunUser,
};
use crate::models::ids::ProjectFlagRunId;
use crate::util::temporal::TemporalClient;
use crate::workflow::project_flag::run::{self, RunState, RunStatus};

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunResponseStatus {
    Completed,
    Running { num_queued: i64 },
    Failed,
    Canceled,
    Terminated,
    TimedOut,
    ContinuedAsNew,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectFlagRunResponse {
    pub id: ProjectFlagRunId,
    pub ruleset_id: Option<uuid::Uuid>,
    pub status: RunResponseStatus,
    /// Projects originally queued, including projects not yet evaluated.
    pub total_projects: i64,
    /// Completed projects, including failed evaluations and deleted-project skips.
    pub num_scanned: i64,
    /// Successfully evaluated projects with at least one flag.
    pub num_flagged: i64,
    /// Total emitted flags, including partial results from failed evaluations.
    pub num_flags: i64,
    /// Successfully evaluated projects with no flags (would be approved).
    pub num_no_flags: i64,
    /// Projects with a project-level or rule-level error, even if also flagged.
    pub num_errors: i64,
    /// Projects skipped because they were deleted before result persistence.
    pub num_skipped: i64,
    pub started_by: Option<ProjectFlagRunUser>,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
}

/// Complete persisted data of a project flag run.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ProjectFlagRunExport {
    pub run: ProjectFlagRunResponse,
    /// Frozen aggregate summary; null until the run has completed.
    pub summary: Option<ProjectFlagRunSummary>,
    /// Every persisted project scan result, including skipped results for
    /// projects deleted before their results were persisted.
    pub results: Vec<ProjectFlagRunExportResult>,
}

impl ProjectFlagRunResponse {
    /// Builds responses for many runs, reading the execution state of runs
    /// which have not completed from Temporal in a single best-effort
    /// visibility query.
    pub async fn from_runs(
        runs: Vec<DBProjectFlagRun>,
        temporal: &TemporalClient,
        pool: &ReadOnlyPgPool,
    ) -> anyhow::Result<Vec<Self>> {
        let ids = runs.iter().map(|run| run.id).collect::<Vec<_>>();
        let incomplete = runs
            .iter()
            .filter(|run| run.completed_at.is_none())
            .map(|run| run.id)
            .collect::<Vec<_>>();
        let (counts, mut states) = tokio::join!(
            DBProjectFlagRunResult::counts(&ids, pool),
            run::states(temporal, &incomplete),
        );
        let mut counts = counts?;
        Ok(runs
            .into_iter()
            .map(|run| {
                let counts = counts.remove(&run.id).unwrap_or_default();
                let state = states.remove(&run.id).unwrap_or(RunState::UNKNOWN);
                Self::from_run(run, state, counts)
            })
            .collect())
    }

    /// Builds the response for a single run, including the reason it closed
    /// unsuccessfully if Temporal reports one.
    pub async fn from_run_with_state(
        run: DBProjectFlagRun,
        temporal: &TemporalClient,
        pool: &ReadOnlyPgPool,
    ) -> anyhow::Result<Self> {
        let ids = [run.id];
        let state = async {
            if run.completed_at.is_some() {
                RunState::UNKNOWN
            } else {
                run::state_or_unknown(temporal, run.id).await
            }
        };
        let (counts, state) =
            tokio::join!(DBProjectFlagRunResult::counts(&ids, pool), state,);
        let counts = counts?.remove(&run.id).unwrap_or_default();
        Ok(Self::from_run(run, state, counts))
    }

    /// Completed runs are reported from Postgres, since Temporal drops their
    /// history after the namespace retention period.
    fn from_run(
        run: DBProjectFlagRun,
        state: RunState,
        counts: ProjectFlagRunCounts,
    ) -> Self {
        let num_queued = (run.total_projects - counts.num_scanned).max(0);
        let state = match run.completed_at {
            Some(completed_at) => RunState {
                status: RunStatus::Completed,
                closed_at: Some(completed_at),
                error: None,
            },
            None => state,
        };
        Self {
            id: run.id.into(),
            ruleset_id: Some(run.ruleset_id),
            status: match state.status {
                RunStatus::Completed => RunResponseStatus::Completed,
                RunStatus::Running => RunResponseStatus::Running { num_queued },
                RunStatus::Failed => RunResponseStatus::Failed,
                RunStatus::Canceled => RunResponseStatus::Canceled,
                RunStatus::Terminated => RunResponseStatus::Terminated,
                RunStatus::TimedOut => RunResponseStatus::TimedOut,
                RunStatus::ContinuedAsNew => RunResponseStatus::ContinuedAsNew,
                RunStatus::Unknown => RunResponseStatus::Unknown,
            },
            total_projects: run.total_projects,
            num_scanned: counts.num_scanned,
            num_flagged: counts.num_flagged,
            num_flags: counts.num_flags,
            num_no_flags: counts.num_no_flags,
            num_errors: counts.num_errors,
            num_skipped: counts.num_skipped,
            started_by: run.started_by,
            started_at: run.started_at,
            completed_at: state.closed_at,
            error: state.error,
        }
    }
}
