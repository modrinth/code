use std::{future::Future, time::Duration};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use temporalio_sdk::activities::ActivityContext;

use crate::database::models::project_flag_item::ProjectFlagRuleRef;
use crate::models::v3::ids::ProjectId;

/// Milestone reported by a project flag activity heartbeat.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    Starting,
    CheckingCache,
    ReadingImage,
    ScanningExplicit,
    ScanningAiGenerated,
    LoadingText,
    ScanningQuestion,
    LoadingBatch,
    LoadingRuleset,
    CompilingRules,
    LoadingContexts,
    ScanningFiles,
    EvaluatingRules,
    PersistingResults,
    Finalizing,
    Publishing,
}

/// Progress details attached to the latest activity heartbeat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Progress {
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruleset_id: Option<uuid::Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_ids: Vec<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<ProjectFlagRuleRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
}

impl Progress {
    pub(crate) fn new(stage: Stage) -> Self {
        Self {
            stage,
            detail: None,
            offset: None,
            ruleset_id: None,
            project_id: None,
            project_ids: Vec::new(),
            project_index: None,
            project_count: None,
            rules: Vec::new(),
            file: None,
            completed: None,
            total: None,
        }
    }

    pub(crate) fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub(crate) fn with_offset(mut self, offset: i32) -> Self {
        self.offset = Some(offset);
        self
    }

    pub(crate) fn with_ruleset_id(mut self, ruleset_id: uuid::Uuid) -> Self {
        self.ruleset_id = Some(ruleset_id);
        self
    }

    pub(crate) fn with_project(mut self, project_id: ProjectId) -> Self {
        self.project_id = Some(project_id);
        self
    }

    pub(crate) fn with_projects(
        mut self,
        project_ids: impl IntoIterator<Item = ProjectId>,
    ) -> Self {
        self.project_ids.extend(project_ids);
        self
    }

    pub(crate) fn with_rules(
        mut self,
        rules: impl IntoIterator<Item = ProjectFlagRuleRef>,
    ) -> Self {
        self.rules.extend(rules);
        self
    }

    pub(crate) fn with_project_position(
        mut self,
        index: usize,
        count: usize,
    ) -> Self {
        self.project_index = Some(index);
        self.project_count = Some(count);
        self
    }

    pub(crate) fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub(crate) fn with_position(
        mut self,
        completed: usize,
        total: usize,
    ) -> Self {
        self.completed = Some(completed);
        self.total = Some(total);
        self
    }
}

pub(crate) async fn record(
    ctx: &ActivityContext,
    progress: Progress,
) -> Result<()> {
    ctx.record_heartbeat(progress).await.map_err(|error| {
        anyhow::anyhow!("recording activity heartbeat: {error}")
    })
}

pub(crate) const LONG_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

pub(crate) const SHORT_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);

/// Keeps recording `progress` while `future` is pending, for operations that
/// can be slow or block on locks, IO, or external services.
pub(crate) async fn keepalive<F, P, T>(
    ctx: &ActivityContext,
    interval: Duration,
    mut progress: P,
    future: F,
) -> T
where
    P: FnMut() -> Progress,
    F: Future<Output = T>,
{
    let ctx = ctx.clone();
    let mut ticker = tokio::time::interval(interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticker.tick().await;
    tokio::pin!(future);
    loop {
        tokio::select! {
            result = &mut future => return result,
            _ = ticker.tick() => {
                let progress = progress();
                if let Err(error) = record(&ctx, progress).await {
                    tracing::warn!(
                        ?error,
                        "recording periodic activity heartbeat failed"
                    );
                }
            }
        }
    }
}
