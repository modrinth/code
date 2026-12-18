//! Fills the scan cache for a project without evaluating or applying rules.
//!
//! Unlike reconciliation, this scans any project regardless of review state,
//! and asks the caller's decision questions instead of the deployed ruleset's.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use temporalio_client::{
    WorkflowGetResultOptions, WorkflowIdConflictPolicy, WorkflowIdReusePolicy,
    WorkflowStartOptions,
};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{WorkflowContext, WorkflowResult};

use super::{
    ACTIVITY_ATTEMPTS, ACTIVITY_HEARTBEAT_TIMEOUT, ACTIVITY_TIMEOUT,
    PROJECT_FLAG_TASK_QUEUE, ProjectFlagActivities, activity_options,
    image_scan, scan_cache::rules_input_hash,
};
use crate::database::models::project_flag_item::DecisionQuestion;
use crate::models::v3::ids::ProjectId;
use crate::util::temporal::TemporalClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiScanInput {
    pub project_id: ProjectId,
    /// Canonicalized, sorted, and deduplicated decision questions.
    pub questions: Vec<DecisionQuestion>,
}

impl AiScanInput {
    pub fn new(project_id: ProjectId, questions: &[DecisionQuestion]) -> Self {
        Self {
            project_id,
            questions: questions
                .iter()
                .map(DecisionQuestion::canonicalized)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        }
    }

    /// Identifies the scan by project and question set, so concurrent
    /// requests for the same scan share one workflow.
    fn workflow_id(&self) -> Result<String> {
        let questions = rules_input_hash(&self.questions)
            .context("hashing AI scan questions")?;
        Ok(format!(
            "project-flag-ai-scan:{}:{}",
            self.project_id,
            questions.to_hex()
        ))
    }
}

/// Runs AI scans for a project and waits for their results to be cached.
pub async fn scan(temporal: &TemporalClient, input: AiScanInput) -> Result<()> {
    let workflow_id = input.workflow_id()?;
    temporal
        .client
        .start_workflow(
            ProjectFlagAiScanWorkflow::run,
            input,
            WorkflowStartOptions::new(PROJECT_FLAG_TASK_QUEUE, workflow_id)
                .id_conflict_policy(WorkflowIdConflictPolicy::UseExisting)
                .id_reuse_policy(WorkflowIdReusePolicy::AllowDuplicate)
                .build(),
        )
        .await
        .context("starting project flag AI scan workflow")?
        .get_result(WorkflowGetResultOptions::default())
        .await
        .context("waiting for project flag AI scan workflow")
}

pub(super) async fn scan_project_questions<W>(
    ctx: &WorkflowContext<W>,
    project_id: ProjectId,
    questions: &[DecisionQuestion],
    maximum_attempts: u32,
) -> WorkflowResult<()> {
    let input = AiScanInput::new(project_id, questions);
    ctx.execute_activity(
        ProjectFlagActivities::scan_questions,
        input,
        activity_options(
            ACTIVITY_TIMEOUT,
            ACTIVITY_HEARTBEAT_TIMEOUT,
            maximum_attempts,
        ),
    )
    .await?;
    Ok(())
}

#[workflow]
#[derive(Default)]
pub struct ProjectFlagAiScanWorkflow;

#[workflow_methods]
impl ProjectFlagAiScanWorkflow {
    #[run]
    pub async fn run(
        ctx: &mut WorkflowContext<Self>,
        input: AiScanInput,
    ) -> WorkflowResult<()> {
        let (images, text) = temporalio_sdk::workflows::join!(
            image_scan::scan_project_images(
                ctx,
                input.project_id,
                ACTIVITY_ATTEMPTS,
            ),
            scan_project_questions(
                ctx,
                input.project_id,
                &input.questions,
                ACTIVITY_ATTEMPTS,
            ),
        );
        images?;
        text?;
        Ok(())
    }
}
