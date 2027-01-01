use anyhow::Result;
use serde::{Deserialize, Serialize};
use temporalio_sdk::activities::ActivityContext;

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
    pub project_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_count: Option<usize>,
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
            project_id: None,
            project_index: None,
            project_count: None,
            file: None,
            completed: None,
            total: None,
        }
    }

    pub(crate) fn with_project(mut self, project_id: ProjectId) -> Self {
        self.project_id = Some(project_id);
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
