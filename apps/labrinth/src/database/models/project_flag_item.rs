use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use ariadne::ids::random_base62;
use chrono::{DateTime, Utc};

use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models::ids::ProjectFlagRuleId;
use crate::models::projects::ReviewOutcome;
use crate::models::thread_issues::NewThreadIssue;
use crate::routes::internal::moderation::TechReviewFilter;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_with::{DisplayFromStr, serde_as};
use utoipa::ToSchema;
use validator::Validate;

use super::{
    DBProjectFlagRuleId, DBProjectFlagRunId, DBProjectId, DBUserId,
    ProjectFlagId,
};

#[derive(
    Clone,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    ToSchema,
)]
#[serde(transparent)]
#[schema(value_type = String, example = "suspicious_url")]
pub struct PatternName(pub String);

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ContextField {
    Title,
    Summary,
    Description,
    Links,
    Slug,
    License,
    Categories,
    AdditionalCategories,
    GalleryTitles,
    GalleryDescriptions,
    VersionNames,
    VersionNumbers,
    VersionChangelogs,
    Filenames,
    ServerAddresses,
    /// The project's active disclosures, including their notes.
    Disclosures,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    ToSchema,
)]
pub struct DecisionQuestion {
    pub question: String,
    pub include_context: Vec<ContextField>,
}

impl DecisionQuestion {
    pub fn canonicalized(&self) -> Self {
        let mut question = self.clone();
        question.include_context.sort();
        question.include_context.dedup();
        question
    }
}

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, Validate, ToSchema)]
pub struct ProjectRuleParams {
    #[validate(length(min = 1, max = 65535))]
    pub expression: String,
    #[serde(default)]
    #[serde_as(as = "BTreeMap<_, DisplayFromStr>")]
    #[schema(value_type = BTreeMap<PatternName, String>)]
    pub scan_files_for: BTreeMap<PatternName, Regex>,
    #[serde(default)]
    pub decision_questions: HashMap<String, DecisionQuestion>,
}

impl ProjectRuleParams {
    pub fn validate_decision_questions(&self) -> Result<()> {
        for (name, question) in &self.decision_questions {
            anyhow::ensure!(
                !question.question.trim().is_empty(),
                "decision question `{name}` must not be blank"
            );
            anyhow::ensure!(
                !question.include_context.is_empty(),
                "decision question `{name}` must include at least one context field"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DBProjectFlagModule {
    pub name: String,
    pub script: String,
    pub created_by: Option<DBUserId>,
    pub created_at: DateTime<Utc>,
    pub updated_by: Option<DBUserId>,
    pub updated_at: DateTime<Utc>,
}

impl DBProjectFlagModule {
    pub async fn list(
        limit: i64,
        offset: i64,
        pool: &ReadOnlyPgPool,
    ) -> Result<Vec<Self>> {
        let rows = sqlx::query!(
            r#"
            SELECT name, script, created_by, created_at, updated_by, updated_at
            FROM project_flag_modules
            ORDER BY name
            LIMIT $1 OFFSET $2
            "#,
            limit,
            offset,
        )
        .fetch_all(&**pool)
        .await
        .context("listing project flag modules")?;
        Ok(rows
            .into_iter()
            .map(|row| Self {
                name: row.name,
                script: row.script,
                created_by: row.created_by.map(DBUserId),
                created_at: row.created_at,
                updated_by: row.updated_by.map(DBUserId),
                updated_at: row.updated_at,
            })
            .collect())
    }

    pub async fn get(
        name: &str,
        pool: &ReadOnlyPgPool,
    ) -> Result<Option<Self>> {
        let row = sqlx::query!(
            r#"
            SELECT name, script, created_by, created_at, updated_by, updated_at
            FROM project_flag_modules
            WHERE name = $1
            "#,
            name,
        )
        .fetch_optional(&**pool)
        .await
        .context("fetching project flag module")?;
        Ok(row.map(|row| Self {
            name: row.name,
            script: row.script,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
        }))
    }

    pub async fn create(
        name: &str,
        script: &str,
        user_id: DBUserId,
        pool: &PgPool,
    ) -> Result<Self> {
        let now = Utc::now();
        let row = sqlx::query!(
            r#"
            INSERT INTO project_flag_modules
                (name, script, created_by, created_at, updated_by, updated_at)
            VALUES ($1, $2, $3, $4, $3, $4)
            RETURNING name, script, created_by, created_at, updated_by, updated_at
            "#,
            name,
            script,
            user_id.0,
            now,
        )
        .fetch_one(pool)
        .await
        .context("creating project flag module")?;
        Ok(Self {
            name: row.name,
            script: row.script,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
        })
    }

    pub async fn update(
        current_name: &str,
        name: &str,
        script: &str,
        user_id: DBUserId,
        pool: &PgPool,
    ) -> Result<Option<Self>> {
        let now = Utc::now();
        let row = sqlx::query!(
            r#"
            UPDATE project_flag_modules
            SET name = $2, script = $3, updated_by = $4, updated_at = $5
            WHERE name = $1
            RETURNING name, script, created_by, created_at, updated_by, updated_at
            "#,
            current_name,
            name,
            script,
            user_id.0,
            now,
        )
        .fetch_optional(pool)
        .await
        .context("updating project flag module")?;
        Ok(row.map(|row| Self {
            name: row.name,
            script: row.script,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
        }))
    }

    pub async fn delete(name: &str, pool: &PgPool) -> Result<bool> {
        let result = sqlx::query!(
            r#"DELETE FROM project_flag_modules WHERE name = $1"#,
            name,
        )
        .execute(pool)
        .await
        .context("deleting project flag module")?;
        Ok(result.rows_affected() > 0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DBProjectFlagRule {
    pub id: DBProjectFlagRuleId,
    pub name: String,
    pub created_by: Option<DBUserId>,
    pub created_at: DateTime<Utc>,
    pub updated_by: Option<DBUserId>,
    pub updated_at: DateTime<Utc>,
    pub params: ProjectRuleParams,
    #[serde(default = "default_rule_enabled")]
    pub enabled: bool,
}

fn default_rule_enabled() -> bool {
    true
}

impl DBProjectFlagRule {
    pub async fn all(pool: &PgPool) -> Result<Vec<Self>> {
        let rows = sqlx::query!(
            r#"
            SELECT id, name, params AS "params: sqlx::types::Json<ProjectRuleParams>",
                created_by, created_at, updated_by, updated_at, enabled
            FROM project_flag_rules
            ORDER BY id
            "#,
        )
        .fetch_all(pool)
        .await
        .context("snapshotting project flag rules")?;

        Ok(rows
            .into_iter()
            .map(|row| Self {
                id: DBProjectFlagRuleId(row.id),
                name: row.name,
                params: row.params.0,
                created_by: row.created_by.map(DBUserId),
                created_at: row.created_at,
                updated_by: row.updated_by.map(DBUserId),
                updated_at: row.updated_at,
                enabled: row.enabled,
            })
            .collect())
    }

    pub async fn list(
        limit: i64,
        offset: i64,
        pool: &ReadOnlyPgPool,
    ) -> Result<Vec<Self>> {
        let rows = sqlx::query!(
            r#"
            SELECT id, name, params AS "params: sqlx::types::Json<ProjectRuleParams>",
                created_by, created_at, updated_by, updated_at, enabled
            FROM project_flag_rules
            ORDER BY created_at DESC, id DESC
            LIMIT $1 OFFSET $2
            "#,
            limit,
            offset,
        )
        .fetch_all(&**pool)
        .await
        .context("listing project flag rules")?;

        Ok(rows
            .into_iter()
            .map(|row| Self {
                id: DBProjectFlagRuleId(row.id),
                name: row.name,
                params: row.params.0,
                created_by: row.created_by.map(DBUserId),
                created_at: row.created_at,
                updated_by: row.updated_by.map(DBUserId),
                updated_at: row.updated_at,
                enabled: row.enabled,
            })
            .collect())
    }

    pub async fn get(
        id: DBProjectFlagRuleId,
        pool: &ReadOnlyPgPool,
    ) -> Result<Option<Self>> {
        let row = sqlx::query!(
            r#"
            SELECT id, name, params AS "params: sqlx::types::Json<ProjectRuleParams>",
                created_by, created_at, updated_by, updated_at, enabled
            FROM project_flag_rules
            WHERE id = $1
            "#,
            id.0,
        )
        .fetch_optional(&**pool)
        .await
        .context("fetching project flag rule")?;

        Ok(row.map(|row| Self {
            id: DBProjectFlagRuleId(row.id),
            name: row.name,
            params: row.params.0,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
            enabled: row.enabled,
        }))
    }

    pub async fn create(
        name: &str,
        params: &ProjectRuleParams,
        enabled: bool,
        user_id: DBUserId,
        pool: &PgPool,
    ) -> Result<Self> {
        let id = random_base62(8) as i64;
        let now = Utc::now();
        let row = sqlx::query!(
            r#"
            INSERT INTO project_flag_rules
                (id, name, params, created_by, created_at, updated_by, updated_at, enabled)
            VALUES ($1, $2, $3, $4, $5, $4, $5, $6)
            RETURNING id, name, params AS "params: sqlx::types::Json<ProjectRuleParams>",
                created_by, created_at, updated_by, updated_at, enabled
            "#,
            id,
            name,
            sqlx::types::Json(params) as _,
            user_id.0,
            now,
            enabled,
        )
        .fetch_one(pool)
        .await
        .context("creating project flag rule")?;

        Ok(Self {
            id: DBProjectFlagRuleId(row.id),
            name: row.name,
            params: row.params.0,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
            enabled: row.enabled,
        })
    }

    pub async fn update(
        id: DBProjectFlagRuleId,
        name: &str,
        params: &ProjectRuleParams,
        enabled: Option<bool>,
        user_id: DBUserId,
        pool: &PgPool,
    ) -> Result<Option<Self>> {
        let now = Utc::now();
        let row = sqlx::query!(
            r#"
            UPDATE project_flag_rules
            SET name = $2, params = $3, updated_by = $4, updated_at = $5,
                enabled = COALESCE($6, enabled)
            WHERE id = $1
            RETURNING id, name, params AS "params: sqlx::types::Json<ProjectRuleParams>",
                created_by, created_at, updated_by, updated_at, enabled
            "#,
            id.0,
            name,
            sqlx::types::Json(params) as _,
            user_id.0,
            now,
            enabled,
        )
        .fetch_optional(pool)
        .await
        .context("updating project flag rule")?;

        Ok(row.map(|row| Self {
            id: DBProjectFlagRuleId(row.id),
            name: row.name,
            params: row.params.0,
            created_by: row.created_by.map(DBUserId),
            created_at: row.created_at,
            updated_by: row.updated_by.map(DBUserId),
            updated_at: row.updated_at,
            enabled: row.enabled,
        }))
    }

    pub async fn delete(
        id: DBProjectFlagRuleId,
        pool: &PgPool,
    ) -> Result<bool> {
        let result = sqlx::query!(
            r#"
            DELETE FROM project_flag_rules
            WHERE id = $1
            "#,
            id.0,
        )
        .execute(pool)
        .await
        .context("deleting project flag rule")?;

        Ok(result.rows_affected() > 0)
    }
}

/// How a flag affects a project's automatic review outcome.
///
/// Variants are declared from highest to lowest precedence: a project
/// receives the outcome of its highest-precedence flag.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FlagOutcome {
    /// Requires manual review, even if another flag would reject the project.
    ManualReviewAlways,
    Reject,
    /// Requires manual review, unless another flag would reject the project.
    ManualReviewHigh,
    #[serde(alias = "withheld")]
    Withhold,
    /// Requires manual review instead of approval, unless another flag would
    /// withhold or reject the project.
    #[default]
    #[serde(alias = "manual_review")]
    ManualReviewLow,
}

impl FlagOutcome {
    /// The automatic review outcome, or `None` if a moderator must decide.
    fn review_outcome(self) -> Option<ReviewOutcome> {
        match self {
            Self::Reject => Some(ReviewOutcome::Rejected),
            Self::Withhold => Some(ReviewOutcome::Withheld),
            Self::ManualReviewAlways
            | Self::ManualReviewHigh
            | Self::ManualReviewLow => None,
        }
    }
}

#[derive(
    Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema,
)]
pub struct ProjectFlagRuleRef {
    pub id: ProjectFlagRuleId,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectFlag {
    pub key: String,
    /// Rule that produced this flag, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<ProjectFlagRuleRef>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub flag_outcome: FlagOutcome,
    #[serde(default)]
    /// Keeps this violation blocking automatic approval after it stops being emitted.
    pub retain_when_resolved: bool,
    /// Thread issues applied to the project when this flag's outcome changes
    /// the project's review outcome to withheld or rejected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apply_issues: Vec<NewThreadIssue>,
    #[serde(flatten)]
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DBProjectFlag {
    pub id: ProjectFlagId,
    pub run_id: Option<DBProjectFlagRunId>,
    pub project_id: DBProjectId,
    pub what: ProjectFlag,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectFlagRuleResult {
    pub flags: Vec<ProjectFlag>,
    pub log: Vec<String>,
    pub error: Option<String>,
}

type RuleResults = BTreeMap<String, ProjectFlagRuleResult>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DBProjectFlagRunResult {
    pub run_id: Option<DBProjectFlagRunId>,
    pub project_id: DBProjectId,
    #[serde(default)]
    pub proposed_review_outcome: Option<ReviewOutcome>,
    #[serde(rename = "rule_results")]
    pub rules: BTreeMap<String, ProjectFlagRuleResult>,
    pub error: Option<String>,
}

/// Persisted data of a project flag run.
///
/// Execution state lives in Temporal; `completed_at` is only set once the run's
/// summary has been finalized.
#[derive(Debug, Clone)]
pub struct DBProjectFlagRun {
    pub id: DBProjectFlagRunId,
    pub ruleset_id: uuid::Uuid,
    pub total_projects: i64,
    pub started_by: Option<ProjectFlagRunUser>,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub flag_counts: BTreeMap<String, i64>,
    pub total_flagged: i64,
    pub total_approved: i64,
    pub total_withheld: i64,
    pub total_rejected: i64,
    pub total_errors: i64,
}

impl DBProjectFlagRun {
    pub async fn insert(
        id: DBProjectFlagRunId,
        ruleset_id: uuid::Uuid,
        total_projects: i64,
        project_ids: &[DBProjectId],
        started_by: DBUserId,
        started_at: DateTime<Utc>,
        pool: &PgPool,
    ) -> Result<()> {
        let project_ids = project_ids
            .iter()
            .map(|project_id| project_id.0)
            .collect::<Vec<_>>();
        sqlx::query!(
            r#"
            INSERT INTO project_flag_runs
                (id, ruleset_id, total_projects, project_ids, started_by, started_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
            id.0,
            ruleset_id,
            total_projects,
            &project_ids,
            started_by.0,
            started_at,
        )
        .execute(pool)
        .await
        .context("inserting project flag run")?;
        Ok(())
    }

    /// Fetches the run's frozen ruleset and up to `limit` of its projects,
    /// starting at `offset` into the run's sorted project list.
    ///
    /// Returns `None` if the run does not exist.
    pub async fn batch(
        id: DBProjectFlagRunId,
        offset: i32,
        limit: i32,
        pool: &PgPool,
    ) -> Result<Option<(uuid::Uuid, Vec<DBProjectId>)>> {
        let row = sqlx::query!(
            r#"
            SELECT ruleset_id, project_ids[$2 + 1 : $2 + $3] AS "project_ids!"
            FROM project_flag_runs
            WHERE id = $1
            "#,
            id.0,
            offset,
            limit,
        )
        .fetch_optional(pool)
        .await
        .context("fetching project flag run batch")?;
        Ok(row.map(|row| {
            (
                row.ruleset_id,
                row.project_ids.into_iter().map(DBProjectId).collect(),
            )
        }))
    }

    pub async fn get(
        id: DBProjectFlagRunId,
        pool: &ReadOnlyPgPool,
    ) -> Result<Option<Self>> {
        Ok(Self::get_many(&[id], pool).await?.pop())
    }

    pub async fn get_many(
        ids: &[DBProjectFlagRunId],
        pool: &ReadOnlyPgPool,
    ) -> Result<Vec<Self>> {
        let ids = ids.iter().map(|id| id.0).collect::<Vec<_>>();
        let rows = sqlx::query!(
            r#"
            SELECT runs.id, runs.ruleset_id, runs.total_projects,
                runs.started_by, users.username AS "started_by_username?",
                runs.started_at, runs.completed_at,
                runs.flag_counts AS "flag_counts: sqlx::types::Json<BTreeMap<String, i64>>",
                runs.total_flagged, runs.total_approved, runs.total_withheld,
                runs.total_rejected, runs.total_errors
            FROM project_flag_runs AS runs
            LEFT JOIN users ON users.id = runs.started_by
            WHERE runs.id = ANY($1)
            ORDER BY runs.started_at DESC, runs.id DESC
            "#,
            &ids,
        )
        .fetch_all(&**pool)
        .await
        .context("fetching project flag runs")?;
        Ok(rows
            .into_iter()
            .map(|row| Self {
                id: DBProjectFlagRunId(row.id),
                ruleset_id: row.ruleset_id,
                total_projects: row.total_projects,
                started_by: row.started_by.zip(row.started_by_username).map(
                    |(id, username)| ProjectFlagRunUser {
                        id: DBUserId(id).into(),
                        username,
                    },
                ),
                started_at: row.started_at,
                completed_at: row.completed_at,
                flag_counts: row.flag_counts.0,
                total_flagged: row.total_flagged,
                total_approved: row.total_approved,
                total_withheld: row.total_withheld,
                total_rejected: row.total_rejected,
                total_errors: row.total_errors,
            })
            .collect())
    }

    pub async fn list(
        limit: i64,
        offset: i64,
        pool: &ReadOnlyPgPool,
    ) -> Result<Vec<Self>> {
        let rows = sqlx::query!(
            r#"
            SELECT runs.id, runs.ruleset_id, runs.total_projects,
                runs.started_by, users.username AS "started_by_username?",
                runs.started_at, runs.completed_at,
                runs.flag_counts AS "flag_counts: sqlx::types::Json<BTreeMap<String, i64>>",
                runs.total_flagged, runs.total_approved, runs.total_withheld,
                runs.total_rejected, runs.total_errors
            FROM project_flag_runs AS runs
            LEFT JOIN users ON users.id = runs.started_by
            ORDER BY runs.started_at DESC, runs.id DESC
            LIMIT $1 OFFSET $2
            "#,
            limit,
            offset,
        )
        .fetch_all(&**pool)
        .await
        .context("listing project flag runs")?;
        Ok(rows
            .into_iter()
            .map(|row| Self {
                id: DBProjectFlagRunId(row.id),
                ruleset_id: row.ruleset_id,
                total_projects: row.total_projects,
                started_by: row.started_by.zip(row.started_by_username).map(
                    |(id, username)| ProjectFlagRunUser {
                        id: DBUserId(id).into(),
                        username,
                    },
                ),
                started_at: row.started_at,
                completed_at: row.completed_at,
                flag_counts: row.flag_counts.0,
                total_flagged: row.total_flagged,
                total_approved: row.total_approved,
                total_withheld: row.total_withheld,
                total_rejected: row.total_rejected,
                total_errors: row.total_errors,
            })
            .collect())
    }

    /// Freezes the run's summary. Runs which were already completed keep their
    /// original summary, so retried finalization is a no-op.
    pub(crate) async fn mark_completed(
        id: DBProjectFlagRunId,
        summary: &ProjectFlagRunSummary,
        transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
    ) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE project_flag_runs
            SET completed_at = CURRENT_TIMESTAMP,
                flag_counts = $2, total_flagged = $3, total_approved = $4,
                total_withheld = $5, total_rejected = $6, total_errors = $7
            WHERE id = $1 AND completed_at IS NULL
            "#,
            id.0,
            sqlx::types::Json(&summary.flag_counts) as _,
            summary.total_flagged,
            summary.total_by_outcome.approved,
            summary.total_by_outcome.withheld,
            summary.total_by_outcome.rejected,
            summary.total_errors,
        )
        .execute(&mut *transaction)
        .await
        .context("completing project flag run")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersistedProjectFlag {
    #[serde(flatten)]
    pub flag: ProjectFlag,
    /// False means no longer current; retained flags still count as violations.
    pub active: bool,
}

/// Combines current emissions with retained evidence, keyed by violation identity.
/// Current evidence wins; retention remains sticky across re-emissions.
pub(crate) fn effective_project_flags<'a>(
    current: impl IntoIterator<Item = &'a ProjectFlag>,
    persisted: impl IntoIterator<Item = &'a ProjectFlag>,
) -> Vec<PersistedProjectFlag> {
    let mut effective = BTreeMap::new();
    for flag in persisted {
        if flag.retain_when_resolved {
            effective.insert(
                flag.key.clone(),
                PersistedProjectFlag {
                    flag: flag.clone(),
                    active: false,
                },
            );
        }
    }
    for flag in current {
        let retained = effective
            .get(&flag.key)
            .is_some_and(|previous| previous.flag.retain_when_resolved);
        let mut flag = flag.clone();
        flag.retain_when_resolved |= retained;
        effective.insert(
            flag.key.clone(),
            PersistedProjectFlag { flag, active: true },
        );
    }
    effective.into_values().collect()
}

/// Approval application must still pass the existing project eligibility gates.
pub(crate) fn effective_project_flag_outcome<'a>(
    in_review: bool,
    flags: impl IntoIterator<Item = &'a PersistedProjectFlag>,
    has_error: bool,
) -> Option<ReviewOutcome> {
    if !in_review || has_error {
        return None;
    }
    flags
        .into_iter()
        .map(|flag| flag.flag.flag_outcome)
        .min()
        .map_or(Some(ReviewOutcome::Approved), FlagOutcome::review_outcome)
}

impl DBProjectFlag {
    pub async fn get_project_flags(
        project_id: DBProjectId,
        pool: &ReadOnlyPgPool,
    ) -> Result<Option<Vec<PersistedProjectFlag>>> {
        Self::get_project_flags_with_executor(project_id, &**pool).await
    }

    pub(crate) async fn get_project_flags_with_executor<'e>(
        project_id: DBProjectId,
        executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    ) -> Result<Option<Vec<PersistedProjectFlag>>> {
        let rows = sqlx::query!(
            r#"
            SELECT CASE WHEN flags.id IS NOT NULL THEN flags.what || jsonb_build_object('active', flags.active) END AS "what?: sqlx::types::Json<PersistedProjectFlag>"
            FROM mods AS projects
            LEFT JOIN project_flags AS flags ON flags.project_id = projects.id
                AND (flags.active OR (flags.what->>'retain_when_resolved')::bool = TRUE)
            WHERE projects.id = $1
            ORDER BY flags.what->>'key', flags.id
            "#,
            project_id.0,
        )
        .fetch_all(executor)
        .await
        .context("fetching project flags")?;

        if rows.is_empty() {
            return Ok(None);
        }
        Ok(Some(
            rows.into_iter()
                .filter_map(|row| row.what.map(|what| what.0))
                .collect(),
        ))
    }

    /// Lists the distinct keys of every flag, sorted.
    pub async fn list_keys(pool: &ReadOnlyPgPool) -> Result<Vec<String>> {
        sqlx::query_scalar!(
            r#"
            SELECT DISTINCT what->>'key' AS "key!"
            FROM project_flags
            ORDER BY 1
            "#,
        )
        .fetch_all(&**pool)
        .await
        .context("listing project flag keys")
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunResultProject {
    pub id: crate::models::ids::ProjectId,
    pub title: String,
    pub slug: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunRuleResult {
    pub name: Option<String>,
    #[serde(flatten)]
    pub result: ProjectFlagRuleResult,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunResult {
    pub project: ProjectFlagRunResultProject,
    /// Proposed review outcome at evaluation time; null for manual review, errors, projects not in review, or legacy results.
    pub proposed_review_outcome: Option<ReviewOutcome>,
    pub rules: BTreeMap<String, ProjectFlagRunRuleResult>,
    /// Effective violations at evaluation time, including resolved retained evidence.
    pub effective_flags: Vec<PersistedProjectFlag>,
    pub num_flags: i64,
    pub error: Option<String>,
    pub evaluated_at: DateTime<Utc>,
}

/// Full data of a project scan result in a run export, including skipped
/// results for projects deleted before their results were persisted.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunExportResult {
    pub project: ProjectFlagRunExportProject,
    /// True when the project was deleted before its result was persisted; the
    /// evaluation data is unavailable.
    pub skipped: bool,
    /// Proposed review outcome at evaluation time; null for manual review, errors, projects not in review, or legacy results.
    pub proposed_review_outcome: Option<ReviewOutcome>,
    pub rules: BTreeMap<String, ProjectFlagRunRuleResult>,
    /// Effective violations at evaluation time, including resolved retained evidence.
    pub effective_flags: Vec<PersistedProjectFlag>,
    pub num_flags: i64,
    pub error: Option<String>,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunExportProject {
    pub id: crate::models::ids::ProjectId,
    /// Null when the project has been deleted since the run.
    pub title: Option<String>,
    pub slug: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectFlagRunResults {
    pub results: Vec<ProjectFlagRunResult>,
    pub total: i64,
    pub flag_counts: Option<BTreeMap<String, i64>>,
    pub total_flagged: Option<i64>,
    pub total_by_outcome: Option<ProjectFlagRunOutcomeCounts>,
    pub total_errors: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ProjectFlagRunSummary {
    pub flag_counts: BTreeMap<String, i64>,
    pub total_flagged: i64,
    pub total_by_outcome: ProjectFlagRunOutcomeCounts,
    pub total_errors: i64,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ProjectFlagRunOutcomeCounts {
    pub approved: i64,
    pub withheld: i64,
    #[serde(default)]
    pub rejected: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectFlagRunCounts {
    pub num_flags: i64,
    pub num_scanned: i64,
    pub num_flagged: i64,
    pub num_no_flags: i64,
    pub num_errors: i64,
    pub num_skipped: i64,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ProjectFlagRunResultFilters {
    pub status: Option<ProjectFlagRunResultStatus>,
    pub rule_id: Option<crate::models::ids::ProjectFlagRuleId>,
    pub flag_key: Option<String>,
    pub project_type: Option<String>,
    /// Filter by technical review queue membership. Defaults to `including`.
    #[serde(default)]
    pub tech_review: TechReviewFilter,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectFlagRunResultStatus {
    Flagged,
    NoFlags,
    Approvable,
    Errors,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectFlagRunResultSort {
    /// Alphabetical by project name.
    ProjectName,
    /// Descending by the number of flag violations.
    FlagCount,
    /// Most recently submitted first.
    Submitted,
    /// Most recently created first.
    Created,
    /// Most recently updated first.
    Updated,
    /// Stable project ID order; preserves the default pagination behavior.
    #[default]
    ProjectId,
}

impl ProjectFlagRunResultSort {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ProjectName => "project_name",
            Self::FlagCount => "flag_count",
            Self::Submitted => "submitted",
            Self::Created => "created",
            Self::Updated => "updated",
            Self::ProjectId => "project_id",
        }
    }
}

impl DBProjectFlagRunResult {
    /// Freeze the existing-project result population. The caller holds the run lock.
    pub(crate) async fn finalize_summary(
        run_id: DBProjectFlagRunId,
        transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
    ) -> Result<ProjectFlagRunSummary> {
        let summary = sqlx::query!(
            r#"
            WITH results AS MATERIALIZED (
                SELECT results.effective_flags, results.error, results.proposed_review_outcome
                FROM project_flag_run_results AS results
                INNER JOIN mods AS projects ON projects.id = results.project_id
                WHERE results.run_id = $1

            ), flag_counts AS (
                SELECT flags.key, COUNT(*) AS count
                FROM results
                CROSS JOIN LATERAL (
                    SELECT DISTINCT flag->>'key' AS key
                    FROM jsonb_array_elements(results.effective_flags) AS flag
                ) AS flags
                GROUP BY flags.key
            )
            SELECT
                COALESCE((SELECT jsonb_object_agg(key, count) FROM flag_counts), '{}'::jsonb) AS "flag_counts!: sqlx::types::Json<BTreeMap<String, i64>>",
                COUNT(*) FILTER (WHERE jsonb_array_length(effective_flags) > 0) AS "total_flagged!",
                COUNT(*) FILTER (WHERE proposed_review_outcome = 'approved') AS "approved!",
                COUNT(*) FILTER (WHERE proposed_review_outcome = 'withheld') AS "withheld!",
                COUNT(*) FILTER (WHERE proposed_review_outcome = 'rejected') AS "rejected!",
                COUNT(*) FILTER (WHERE error IS NOT NULL) AS "total_errors!"
            FROM results
            "#,
            run_id.0,
        )
        .fetch_one(&mut *transaction)
        .await
        .context("aggregating project flag run summary")?;
        Ok(ProjectFlagRunSummary {
            flag_counts: summary.flag_counts.0,
            total_flagged: summary.total_flagged,
            total_by_outcome: ProjectFlagRunOutcomeCounts {
                approved: summary.approved,
                withheld: summary.withheld,
                rejected: summary.rejected,
            },
            total_errors: summary.total_errors,
        })
    }

    pub async fn counts(
        run_ids: &[DBProjectFlagRunId],
        pool: &ReadOnlyPgPool,
    ) -> Result<HashMap<DBProjectFlagRunId, ProjectFlagRunCounts>> {
        let ids = run_ids.iter().map(|id| id.0).collect::<Vec<_>>();
        let rows = sqlx::query!(
            r#"
            SELECT run_id AS "run_id!", COUNT(*) AS "num_scanned!",
                COALESCE(SUM(num_flags), 0)::bigint AS "num_flags!",
                COUNT(*) FILTER (WHERE NOT skipped AND error IS NULL AND num_flags > 0) AS "num_flagged!",
                COUNT(*) FILTER (WHERE NOT skipped AND error IS NULL AND num_flags = 0) AS "num_no_flags!",
                COUNT(*) FILTER (WHERE NOT skipped AND error IS NOT NULL) AS "num_errors!",
                COUNT(*) FILTER (WHERE skipped) AS "num_skipped!"
            FROM project_flag_run_results
            WHERE run_id = ANY($1)
            GROUP BY run_id
            "#,
            &ids,
        )
        .fetch_all(&**pool)
        .await
        .context("aggregating project flag run results")?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    DBProjectFlagRunId(row.run_id),
                    ProjectFlagRunCounts {
                        num_flags: row.num_flags,
                        num_scanned: row.num_scanned,
                        num_flagged: row.num_flagged,
                        num_no_flags: row.num_no_flags,
                        num_errors: row.num_errors,
                        num_skipped: row.num_skipped,
                    },
                )
            })
            .collect())
    }

    /// Exports every persisted result of a run, including skipped results
    /// for projects deleted before their results were persisted.
    pub async fn export(
        run_id: DBProjectFlagRunId,
        pool: &ReadOnlyPgPool,
    ) -> Result<Vec<ProjectFlagRunExportResult>> {
        let rows = sqlx::query!(
            r#"
            SELECT results.project_id, projects.name AS "title?", projects.slug,
                projects.icon_url,
                results.rule_results AS "rules: sqlx::types::Json<RuleResults>",
                results.num_flags, results.error, results.evaluated_at,
                results.proposed_review_outcome, results.skipped,
                results.effective_flags AS "effective_flags: sqlx::types::Json<Vec<PersistedProjectFlag>>"
            FROM project_flag_run_results AS results
            LEFT JOIN mods AS projects ON projects.id = results.project_id
            WHERE results.run_id = $1
            ORDER BY results.project_id
            "#,
            run_id.0,
        )
        .fetch_all(&**pool)
        .await
        .context("exporting project flag run results")?;
        let mut rule_ids = rows
            .iter()
            .flat_map(|row| row.rules.0.keys())
            .map(|id| id.parse::<i64>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("parsing project flag result rule IDs")?;
        rule_ids.sort_unstable();
        rule_ids.dedup();
        let names = sqlx::query!(
            r#"SELECT id, name FROM project_flag_rules WHERE id = ANY($1)"#,
            &rule_ids,
        )
        .fetch_all(&**pool)
        .await
        .context("fetching project flag rule names")?
        .into_iter()
        .map(|row| (row.id.to_string(), row.name))
        .collect::<BTreeMap<_, _>>();
        Ok(rows
            .into_iter()
            .map(|row| ProjectFlagRunExportResult {
                project: ProjectFlagRunExportProject {
                    id: DBProjectId(row.project_id).into(),
                    title: row.title,
                    slug: row.slug,
                    icon_url: row.icon_url,
                },
                skipped: row.skipped,
                rules: row
                    .rules
                    .0
                    .into_iter()
                    .map(|(id, result)| {
                        let name = names.get(&id).cloned();
                        (id, ProjectFlagRunRuleResult { name, result })
                    })
                    .collect(),
                proposed_review_outcome: row
                    .proposed_review_outcome
                    .map(|outcome| ReviewOutcome::from_string(&outcome)),
                effective_flags: row.effective_flags.0,
                num_flags: row.num_flags,
                error: row.error,
                evaluated_at: row.evaluated_at,
            })
            .collect())
    }

    pub async fn list(
        run_id: DBProjectFlagRunId,
        limit: i64,
        offset: i64,
        filters: &ProjectFlagRunResultFilters,
        sort: &ProjectFlagRunResultSort,
        pool: &ReadOnlyPgPool,
    ) -> Result<ProjectFlagRunResults> {
        let rule_id = filters
            .rule_id
            .map(|id| DBProjectFlagRuleId::from(id).0.to_string());
        let status = filters.status.as_ref().map(|status| match status {
            ProjectFlagRunResultStatus::Flagged => "flagged",
            ProjectFlagRunResultStatus::NoFlags => "no_flags",
            ProjectFlagRunResultStatus::Approvable => "approvable",
            ProjectFlagRunResultStatus::Errors => "errors",
        });
        let total = sqlx::query_scalar!(
            r#"SELECT COUNT(*) AS "total!"
            FROM project_flag_run_results AS results
            INNER JOIN mods AS projects ON projects.id = results.project_id
            WHERE results.run_id = $1
                AND ($2::text IS NULL OR results.rule_results ? $2)
                AND ($3::text IS NULL OR CASE $3
                    WHEN 'flagged' THEN jsonb_array_length(CASE WHEN $2::text IS NULL THEN results.effective_flags ELSE results.rule_results->$2->'flags' END) > 0
                    WHEN 'no_flags' THEN (CASE WHEN $2::text IS NULL THEN results.error IS NULL ELSE results.rule_results->$2->>'error' IS NULL END)
                        AND jsonb_array_length(CASE WHEN $2::text IS NULL THEN results.effective_flags ELSE results.rule_results->$2->'flags' END) = 0
                    WHEN 'approvable' THEN results.proposed_review_outcome = 'approved'
                    WHEN 'errors' THEN CASE WHEN $2::text IS NULL THEN results.error IS NOT NULL ELSE results.rule_results->$2->>'error' IS NOT NULL END
                END)
                AND ($4::text IS NULL OR EXISTS (
                    SELECT 1 FROM jsonb_array_elements(CASE WHEN $2::text IS NULL THEN results.effective_flags ELSE results.rule_results->$2->'flags' END) flag
                    WHERE flag->>'key' = $4
                ))
                AND ($5::text IS NULL OR EXISTS (
                    SELECT 1 FROM versions v
                    INNER JOIN loaders_versions lv ON lv.version_id = v.id
                    INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                    INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                    WHERE v.mod_id = projects.id AND pt.name = $5
                ))
                AND ($6::bool IS NULL OR EXISTS (
                    SELECT 1 FROM delphi_tech_review_queue queued
                    WHERE queued.project_id = results.project_id
                ) = $6)"#,
            run_id.0,
            rule_id,
            status,
            filters.flag_key,
            filters.project_type,
            filters.tech_review.in_tech_review(),
        )
        .fetch_one(&**pool)
        .await
        .context("counting project flag run results")?;

        let rows = sqlx::query!(
            r#"
            SELECT projects.id, projects.name AS title, projects.slug, projects.icon_url,
                results.rule_results AS "rules: sqlx::types::Json<RuleResults>",
                results.num_flags, results.error, results.evaluated_at, results.proposed_review_outcome,
                results.effective_flags AS "effective_flags: sqlx::types::Json<Vec<PersistedProjectFlag>>"
            FROM project_flag_run_results AS results
            INNER JOIN mods AS projects ON projects.id = results.project_id
            WHERE results.run_id = $1
                AND ($4::text IS NULL OR results.rule_results ? $4)
                AND ($5::text IS NULL OR CASE $5
                    WHEN 'flagged' THEN jsonb_array_length(CASE WHEN $4::text IS NULL THEN results.effective_flags ELSE results.rule_results->$4->'flags' END) > 0
                    WHEN 'no_flags' THEN (CASE WHEN $4::text IS NULL THEN results.error IS NULL ELSE results.rule_results->$4->>'error' IS NULL END)
                        AND jsonb_array_length(CASE WHEN $4::text IS NULL THEN results.effective_flags ELSE results.rule_results->$4->'flags' END) = 0
                    WHEN 'approvable' THEN results.proposed_review_outcome = 'approved'
                    WHEN 'errors' THEN CASE WHEN $4::text IS NULL THEN results.error IS NOT NULL ELSE results.rule_results->$4->>'error' IS NOT NULL END
                END)
                AND ($6::text IS NULL OR EXISTS (
                    SELECT 1 FROM jsonb_array_elements(CASE WHEN $4::text IS NULL THEN results.effective_flags ELSE results.rule_results->$4->'flags' END) flag
                    WHERE flag->>'key' = $6
                ))
                AND ($7::text IS NULL OR EXISTS (
                    SELECT 1 FROM versions v
                    INNER JOIN loaders_versions lv ON lv.version_id = v.id
                    INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                    INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                    WHERE v.mod_id = projects.id AND pt.name = $7
                ))
                AND ($8::bool IS NULL OR EXISTS (
                    SELECT 1 FROM delphi_tech_review_queue queued
                    WHERE queued.project_id = results.project_id
                ) = $8)
            ORDER BY
                CASE WHEN $9::text = 'project_name' THEN lower(projects.name) END ASC,
                CASE WHEN $9::text = 'project_name' THEN projects.name END ASC,
                CASE WHEN $9::text = 'flag_count' THEN results.num_flags END DESC,
                CASE WHEN $9::text = 'submitted' THEN projects.queued END DESC NULLS LAST,
                CASE WHEN $9::text = 'created' THEN projects.published END DESC,
                CASE WHEN $9::text = 'updated' THEN projects.updated END DESC,
                results.project_id
            LIMIT $2 OFFSET $3
            "#,
            run_id.0,
            limit,
            offset,
            rule_id,
            status,
            filters.flag_key,
            filters.project_type,
            filters.tech_review.in_tech_review(),
            sort.as_str(),
        )
        .fetch_all(&**pool)
        .await
        .context("fetching project flag run results")?;
        let mut rows = rows;
        if let Some(rule_id) = &rule_id {
            for row in &mut rows {
                row.rules.0.retain(|id, _| id == rule_id);
            }
        }
        let mut rule_ids = rows
            .iter()
            .flat_map(|row| row.rules.0.keys())
            .map(|id| id.parse::<i64>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("parsing project flag result rule IDs")?;
        rule_ids.sort_unstable();
        rule_ids.dedup();
        let names = sqlx::query!(
            r#"SELECT id, name FROM project_flag_rules WHERE id = ANY($1)"#,
            &rule_ids,
        )
        .fetch_all(&**pool)
        .await
        .context("fetching project flag rule names")?
        .into_iter()
        .map(|row| (row.id.to_string(), row.name))
        .collect::<BTreeMap<_, _>>();
        Ok(ProjectFlagRunResults {
            results: rows
                .into_iter()
                .map(|row| ProjectFlagRunResult {
                    project: ProjectFlagRunResultProject {
                        id: DBProjectId(row.id).into(),
                        title: row.title,
                        slug: row.slug,
                        icon_url: row.icon_url,
                    },
                    rules: row
                        .rules
                        .0
                        .into_iter()
                        .map(|(id, result)| {
                            let name = names.get(&id).cloned();
                            (id, ProjectFlagRunRuleResult { name, result })
                        })
                        .collect(),
                    proposed_review_outcome: row
                        .proposed_review_outcome
                        .map(|outcome| ReviewOutcome::from_string(&outcome)),
                    effective_flags: row.effective_flags.0,
                    num_flags: row.num_flags,
                    error: row.error,
                    evaluated_at: row.evaluated_at,
                })
                .collect(),
            total,
            flag_counts: None,
            total_flagged: None,
            total_by_outcome: None,
            total_errors: None,
        })
    }

    /// Persists results, skipping projects that were deleted in the meantime.
    ///
    /// The runs the results belong to are locked first; if any of them has
    /// been deleted, or `is_cancelled` returns true once they are locked,
    /// nothing is written.
    pub async fn upsert_many(
        results: Vec<Self>,
        pool: &PgPool,
        is_cancelled: impl Fn() -> bool,
    ) -> Result<()> {
        if results.is_empty() {
            return Ok(());
        }
        let project_ids = results
            .iter()
            .map(|result| result.project_id.0)
            .collect::<Vec<_>>();
        let mut run_ids = results
            .iter()
            .filter_map(|result| result.run_id.map(|id| id.0))
            .collect::<Vec<_>>();
        run_ids.sort_unstable();
        run_ids.dedup();
        #[derive(Serialize)]
        struct ResultPayload {
            id: uuid::Uuid,
            #[serde(flatten)]
            result: DBProjectFlagRunResult,
            effective_flags: Vec<PersistedProjectFlag>,
            skipped: bool,
        }

        let mut run_results = std::collections::HashMap::new();
        let mut standalone_results = Vec::new();
        for mut result in results {
            if result.error.is_none() {
                let errors = result
                    .rules
                    .iter()
                    .filter_map(|(rule_id, rule)| {
                        rule.error
                            .as_ref()
                            .map(|error| format!("{rule_id}: {error}"))
                    })
                    .collect::<Vec<_>>();
                if !errors.is_empty() {
                    result.error = Some(errors.join("\n"));
                }
            }
            if let Some(run_id) = result.run_id {
                run_results.insert((run_id, result.project_id), result);
            } else {
                standalone_results.push(result);
            }
        }
        let results =
            run_results
                .into_values()
                .chain(standalone_results)
                .map(|result| ResultPayload {
                    id: uuid::Uuid::now_v7(),
                    result,
                    effective_flags: Vec::new(),
                    skipped: false,
                });
        let mut transaction = pool
            .begin()
            .await
            .context("starting project flag results transaction")?;
        for id in &run_ids {
            let id = DBProjectFlagRunId(*id);
            let exists = crate::workflow::project_flag::run::lock_run(
                &mut transaction,
                id,
            )
            .await?;
            if !exists || is_cancelled() {
                return Ok(());
            }
        }
        let surviving_projects = sqlx::query!(
            r#"
            SELECT id, in_review FROM mods
            WHERE id = ANY($1)
            ORDER BY id
            FOR UPDATE
            "#,
            &project_ids,
        )
        .fetch_all(&mut transaction)
        .await
        .context("locking projects for project flag results")?;
        let retained = sqlx::query!(
            r#"SELECT project_id, what AS "what!: sqlx::types::Json<ProjectFlag>"
            FROM project_flags
            WHERE project_id = ANY($1) AND (what->>'retain_when_resolved')::bool = TRUE
            ORDER BY project_id, what->>'key', id"#,
            &project_ids,
        ).fetch_all(&mut transaction).await.context("loading retained project flag evidence")?;
        let mut retained_by_project: HashMap<i64, Vec<ProjectFlag>> =
            HashMap::new();
        for row in retained {
            retained_by_project
                .entry(row.project_id)
                .or_default()
                .push(row.what.0);
        }
        let results = results
            .filter_map(|mut payload| {
                let index = surviving_projects.binary_search_by_key(
                    &payload.result.project_id.0,
                    |project| project.id,
                );
                let Ok(index) = index else {
                    payload.result.run_id?;
                    payload.skipped = true;
                    payload.result.rules.clear();
                    payload.result.error = None;
                    payload.result.proposed_review_outcome = None;
                    return Some(payload);
                };
                let project = &surviving_projects[index];
                payload.effective_flags = effective_project_flags(
                    payload.result.rules.values().flat_map(|rule| &rule.flags),
                    retained_by_project.get(&project.id).into_iter().flatten(),
                );
                payload.result.proposed_review_outcome =
                    effective_project_flag_outcome(
                        project.in_review,
                        &payload.effective_flags,
                        payload.result.error.is_some(),
                    );
                Some(payload)
            })
            .collect::<Vec<_>>();
        let results = serde_json::to_value(results)
            .context("serializing project flag run results")?;
        sqlx::query!(
            r#"
            INSERT INTO project_flag_run_results
                (id, run_id, project_id, rule_results, num_flags, error, proposed_review_outcome, effective_flags, skipped)
            SELECT results.id, results.run_id, results.project_id, results.rule_results,
                jsonb_array_length(results.effective_flags)::BIGINT,
                results.error, results.proposed_review_outcome, results.effective_flags, results.skipped
            FROM jsonb_to_recordset($1) AS results(
                id UUID, run_id BIGINT, project_id BIGINT, rule_results JSONB, error TEXT,
                proposed_review_outcome TEXT, effective_flags JSONB, skipped BOOLEAN
            )
            ORDER BY results.run_id, results.project_id
            ON CONFLICT (run_id, project_id) DO NOTHING
            "#,
            results,
        )
        .execute(&mut transaction)
        .await
        .context("persisting project flag run results")?;
        transaction
            .commit()
            .await
            .context("committing project flag run results")?;
        Ok(())
    }
}

#[cfg(test)]
mod skipped_result_tests {
    use super::*;
    use crate::test::{
        api_common::ApiProject,
        api_v3::ApiV3,
        database::{ADMIN_USER_PAT, USER_USER_PAT, generate_random_name},
        dummy_data::TestFile,
        environment::{TestEnvironment, with_test_environment},
    };

    /// Returns four projects, creating fixture projects when the template DB
    /// does not already provide enough (it only seeds two).
    async fn four_run_projects(env: &TestEnvironment<ApiV3>) -> Vec<i64> {
        let projects =
            sqlx::query_scalar!("SELECT id FROM mods ORDER BY id LIMIT 4")
                .fetch_all(&env.db.pool)
                .await
                .unwrap();
        for _ in projects.len()..4 {
            let slug = generate_random_name("run-fixture");
            env.setup_api
                .add_public_project(
                    &slug,
                    Some(TestFile::build_random_jar()),
                    None,
                    USER_USER_PAT,
                )
                .await;
        }
        sqlx::query_scalar!("SELECT id FROM mods ORDER BY id LIMIT 4")
            .fetch_all(&env.db.pool)
            .await
            .unwrap()
    }

    /// Creates a running run row with an isolated ruleset for result tests.
    async fn create_run(pool: &PgPool) -> DBProjectFlagRunId {
        let mut transaction = pool.begin().await.unwrap();
        let id = crate::database::models::ids::generate_project_flag_run_id(
            &mut transaction,
        )
        .await
        .unwrap();
        let ruleset_id = uuid::Uuid::now_v7();
        sqlx::query!(
            r#"INSERT INTO project_flag_rulesets (id, content_hash, rules, modules)
            VALUES ($1, $2, '[]'::jsonb, '{}'::jsonb)"#,
            ruleset_id,
            ruleset_id.to_string(),
        )
        .execute(&mut transaction)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO project_flag_runs
                (id, ruleset_id, total_projects, started_at)
            VALUES ($1, $2, 0, CURRENT_TIMESTAMP)"#,
            id.0,
            ruleset_id,
        )
        .execute(&mut transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        id
    }

    #[actix_rt::test]
    async fn result_filters_intersect_before_pagination() {
        with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
            let pool = &env.db.pool;
            let ro_pool = ReadOnlyPgPool::from(pool.clone());
            let run_id = create_run(pool).await;
            let projects = four_run_projects(&env).await;
            assert_eq!(projects.len(), 4);
            for (index, project) in projects.iter().enumerate() {
                let rule = match index {
                    0 => serde_json::json!({"flags": [{"key": "emitted"}], "log": [], "error": null}),
                    1 => serde_json::json!({"flags": [], "log": [], "error": null}),
                    _ => serde_json::json!({"flags": [], "log": [], "error": "scan failed"}),
                };
                let rules = if index == 3 { serde_json::json!({}) } else {
                    serde_json::json!({"123": rule, "456": {"flags": [], "log": [], "error": null}})
                };
                let error = (index == 2).then_some("evaluation failed");
                let outcome = (index == 1).then_some("approved");
                let flags = if index == 0 { serde_json::json!([{"key": "retained", "active": false}]) } else { serde_json::json!([]) };
                sqlx::query!(r#"INSERT INTO project_flag_run_results
                    (id, run_id, project_id, rule_results, num_flags, effective_flags, error, proposed_review_outcome)
                    VALUES ($1, $2, $3, $4, 0, $5, $6, $7)"#,
                    uuid::Uuid::now_v7(), run_id.0, project, rules, flags, error, outcome)
                    .execute(pool).await.unwrap();
            }
            for (rule, status, key, expected) in [
                (false, None, None, 4),
                (true, None, None, 3),
                (true, Some(ProjectFlagRunResultStatus::NoFlags), None, 1),
                (false, Some(ProjectFlagRunResultStatus::NoFlags), None, 2),
                (true, Some(ProjectFlagRunResultStatus::Errors), None, 1),
                (false, Some(ProjectFlagRunResultStatus::Errors), None, 1),
                (true, Some(ProjectFlagRunResultStatus::Flagged), Some("emitted"), 1),
                (false, Some(ProjectFlagRunResultStatus::Flagged), Some("emitted"), 0),
                (false, None, Some("retained"), 1),
                (true, None, Some("retained"), 0),
                (true, Some(ProjectFlagRunResultStatus::Approvable), None, 1),
                (true, Some(ProjectFlagRunResultStatus::Approvable), Some("emitted"), 0),
            ] {
                let filters = ProjectFlagRunResultFilters {
                    rule_id: rule.then_some(crate::models::ids::ProjectFlagRuleId(123)),
                    status, flag_key: key.map(str::to_owned), project_type: None,
                    tech_review: TechReviewFilter::Including,
                };
                for offset in [0, 1, 100] {
                    let page = DBProjectFlagRunResult::list(run_id, 1, offset, &filters, &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
                    assert_eq!(page.total, expected);
                    assert_eq!(page.results.len() as i64, (expected - offset).clamp(0, 1));
                    if rule {
                        assert!(page.results.iter().all(|result| result.rules.len() == 1 && result.rules.contains_key("123")));
                    }
                    assert!(page.flag_counts.is_none());
                }
            }
            let types = sqlx::query!(r#"SELECT DISTINCT pt.name, v.mod_id
                FROM versions v
                JOIN loaders_versions lv ON lv.version_id = v.id
                JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.mod_id = ANY($1)"#, &projects).fetch_all(pool).await.unwrap();
            assert!(!types.is_empty());
            for name in types.iter().map(|row| &row.name) {
                let filters = ProjectFlagRunResultFilters { project_type: Some(name.clone()), ..Default::default() };
                let page = DBProjectFlagRunResult::list(run_id, 100, 0, &filters, &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
                assert_eq!(page.total as usize, types.iter().filter(|row| &row.name == name).count());
            }
            sqlx::query!(r#"DELETE FROM delphi_tech_review_queue WHERE project_id = ANY($1)"#, &projects)
                .execute(pool).await.unwrap();
            sqlx::query!(r#"INSERT INTO delphi_tech_review_queue (project_id) VALUES ($1)"#, projects[0])
                .execute(pool).await.unwrap();
            for (tech_review, expected) in [
                (TechReviewFilter::Including, 4),
                (TechReviewFilter::Only, 1),
                (TechReviewFilter::Exclude, 3),
            ] {
                let filters = ProjectFlagRunResultFilters { tech_review, ..Default::default() };
                let page = DBProjectFlagRunResult::list(run_id, 100, 0, &filters, &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
                assert_eq!(page.total, expected);
                assert_eq!(page.results.len() as i64, expected);
            }
        }).await;
    }

    #[actix_rt::test]
    async fn result_aggregates_use_snapshots_and_ignore_pagination() {
        with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
            let pool = &env.db.pool;
            let ro_pool = ReadOnlyPgPool::from(pool.clone());
            let run_id = create_run(pool).await;
            let projects = four_run_projects(&env).await;
            assert_eq!(projects.len(), 4);
            let flag = serde_json::json!({"key": "shared", "active": true});
            let retained = serde_json::json!({"key": "retained", "active": false, "retain_when_resolved": true});
            for (index, project_id) in projects.iter().copied().chain(std::iter::once(-1)).enumerate() {
                let (flags, outcome, error) = match index {
                    0 => (serde_json::json!([flag, flag, retained]), Some("withheld"), None),
                    1 => (serde_json::json!([flag]), None, Some("rule failed")),
                    2 => (serde_json::json!([]), Some("approved"), None),
                    3 => (serde_json::json!([]), None, None),
                    _ => (serde_json::json!([flag]), Some("withheld"), Some("deleted")),
                };
                sqlx::query!(r#"
                    INSERT INTO project_flag_run_results
                        (id, run_id, project_id, effective_flags, num_flags, proposed_review_outcome, error, skipped)
                    VALUES ($1, $2, $3, $4, 0, $5, $6, $7)
                "#, uuid::Uuid::now_v7(), run_id.0, project_id, flags, outcome, error, index == 4)
                    .execute(pool).await.unwrap();
            }
            let pending = DBProjectFlagRunResult::list(run_id, 1, 0, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
            assert_eq!(pending.total, 4);
            assert!(pending.flag_counts.is_none());
            assert!(pending.total_flagged.is_none());
            assert!(pending.total_errors.is_none());
            assert!(pending.total_by_outcome.is_none());

            let mut transaction = pool.begin().await.unwrap();
            crate::workflow::project_flag::run::lock_run(&mut transaction, run_id).await.unwrap();
            DBProjectFlagRunResult::finalize_summary(run_id, &mut transaction).await.unwrap();
            transaction.rollback().await.unwrap();
            assert!(DBProjectFlagRunResult::list(run_id, 1, 0, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap().flag_counts.is_none());
            let mut transaction = pool.begin().await.unwrap();
            crate::workflow::project_flag::run::lock_run(&mut transaction, run_id).await.unwrap();
            let summary = DBProjectFlagRunResult::finalize_summary(run_id, &mut transaction).await.unwrap();
            transaction.commit().await.unwrap();
            assert_eq!(summary.total_flagged, 2);
            assert_eq!(summary.total_errors, 1);
            assert_eq!(summary.total_by_outcome.approved, 1);
            assert_eq!(summary.total_by_outcome.withheld, 1);
            assert_eq!(summary.flag_counts, BTreeMap::from([("shared".into(), 2), ("retained".into(), 1)]));
            for (limit, offset, expected_len) in [(1, 0, 1), (2, 2, 2), (1, 100, 0)] {
                let results = DBProjectFlagRunResult::list(run_id, limit, offset, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
                assert_eq!(results.results.len(), expected_len);
                assert_eq!(results.total, 4);

                assert!(results.flag_counts.is_none());
                assert!(results.total_flagged.is_none());
                assert!(results.total_errors.is_none());
                assert!(results.total_by_outcome.is_none());
            }
            let deleted = crate::models::ids::ProjectId(projects[0] as u64).to_string();
            let response = env.api.remove_project(&deleted, ADMIN_USER_PAT).await;
            assert_eq!(response.status(), actix_http::StatusCode::NO_CONTENT);
            let mut transaction = pool.begin().await.unwrap();
            crate::workflow::project_flag::run::lock_run(&mut transaction, run_id).await.unwrap();
            let retried_summary = DBProjectFlagRunResult::finalize_summary(run_id, &mut transaction).await.unwrap();
            transaction.commit().await.unwrap();
            let retried = DBProjectFlagRunResult::list(run_id, 10, 0, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
            assert_eq!(retried.total, 3);
            assert_eq!(retried.results.len(), 3);
            assert!(retried.flag_counts.is_none());

            assert_eq!(retried_summary.total_flagged, 1);
            assert_eq!(retried_summary.total_errors, 1);
            assert_eq!(retried_summary.total_by_outcome.approved, 1);
            assert_eq!(retried_summary.total_by_outcome.withheld, 0);
            assert_eq!(retried_summary.flag_counts, BTreeMap::from([("shared".into(), 1)]));
            let empty_id = DBProjectFlagRunId::from(crate::models::ids::ProjectFlagRunId(ariadne::ids::random_base62(8)));
            let historical = DBProjectFlagRunResult::list(empty_id, 10, 0, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
            assert!(historical.flag_counts.is_none());
            let mut transaction = pool.begin().await.unwrap();
            crate::workflow::project_flag::run::lock_run(&mut transaction, empty_id).await.unwrap();
            let empty_summary = DBProjectFlagRunResult::finalize_summary(empty_id, &mut transaction).await.unwrap();
            transaction.commit().await.unwrap();
            let empty = DBProjectFlagRunResult::list(empty_id, 10, 0, &ProjectFlagRunResultFilters::default(), &ProjectFlagRunResultSort::default(), &ro_pool).await.unwrap();
            assert!(empty.results.is_empty());
            assert_eq!(empty.total, 0);
            assert!(empty.flag_counts.is_none());

            assert!(empty_summary.flag_counts.is_empty());
            assert_eq!(empty_summary.total_flagged, 0);
            assert_eq!(empty_summary.total_errors, 0);
            assert_eq!(empty_summary.total_by_outcome.approved, 0);
            assert_eq!(empty_summary.total_by_outcome.withheld, 0);
        }).await;
    }

    #[actix_rt::test]
    async fn deleted_projects_complete_idempotently_without_resurrecting_runs()
    {
        with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
            let pool = &env.db.pool;
            let existing = sqlx::query_scalar!(r#"SELECT id FROM mods ORDER BY id LIMIT 1"#)
                .fetch_one(pool).await.unwrap();
            let ro_pool = ReadOnlyPgPool::from(pool.clone());
            for projects in [vec![existing, -1], vec![-1, -2]] {
                let run_id = create_run(pool).await;
                let results = projects.into_iter().map(|id| DBProjectFlagRunResult {
                    run_id: Some(run_id), project_id: DBProjectId(id),
                    proposed_review_outcome: Some(ReviewOutcome::Approved),
                    rules: BTreeMap::new(), error: None,
                }).collect::<Vec<_>>();
                let (first, retry) = tokio::join!(
                    DBProjectFlagRunResult::upsert_many(results.clone(), pool, || false),
                    DBProjectFlagRunResult::upsert_many(results.clone(), pool, || false),
                );
                first.unwrap(); retry.unwrap();
                let counts = DBProjectFlagRunResult::counts(&[run_id], &ro_pool).await.unwrap().remove(&run_id).unwrap();
                assert_eq!(counts.num_scanned, 2);
                let skipped = if results[0].project_id.0 == existing { 1 } else { 2 };
                assert_eq!(counts.num_skipped, skipped);
                assert_eq!(counts.num_no_flags, 2 - skipped);
                assert_eq!(counts.num_errors, 0);
                assert_eq!(counts.num_flagged, 0);
                let tombstones = sqlx::query!(r#"
                    SELECT rule_results, effective_flags, proposed_review_outcome, error, num_flags
                    FROM project_flag_run_results WHERE run_id = $1 AND skipped
                "#, run_id.0).fetch_all(pool).await.unwrap();
                assert_eq!(tombstones.len() as i64, skipped);
                for row in tombstones {
                    assert_eq!(row.rule_results, serde_json::json!({}));
                    assert_eq!(row.effective_flags, serde_json::json!([]));
                    assert!(row.proposed_review_outcome.is_none());
                    assert!(row.error.is_none());
                    assert_eq!(row.num_flags, 0);
                }
                sqlx::query!(r#"DELETE FROM project_flag_run_results WHERE run_id = $1"#, run_id.0)
                    .execute(pool).await.unwrap();
                DBProjectFlagRunResult::upsert_many(results, pool, || true).await.unwrap();
                assert!(DBProjectFlagRunResult::counts(&[run_id], &ro_pool).await.unwrap().is_empty());
            }
        }).await;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProjectFlagRunUser {
    pub id: ariadne::ids::UserId,
    pub username: String,
}

pub async fn project_flag_ruleset_snapshot(
    pool: &PgPool,
    ruleset_id: uuid::Uuid,
) -> Result<Option<crate::workflow::project_flag::run::RunSnapshot>> {
    let row = sqlx::query!(
        r#"
        SELECT rules, modules FROM project_flag_rulesets WHERE id = $1
    "#,
        ruleset_id
    )
    .fetch_optional(pool)
    .await
    .context("loading project flag ruleset")?;
    row.map(|row| {
        Ok(crate::workflow::project_flag::run::RunSnapshot {
            rules: serde_json::from_value(row.rules)
                .context("decoding deployed rules")?,
            modules: serde_json::from_value(row.modules)
                .context("decoding deployed modules")?,
        })
    })
    .transpose()
}

pub(crate) async fn freeze_project_flag_ruleset(
    user_id: DBUserId,
    transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
) -> Result<uuid::Uuid> {
    let row = sqlx::query!(r#"
        SELECT
            COALESCE((SELECT jsonb_agg(to_jsonb(rules) ORDER BY rules.id) FROM project_flag_rules AS rules WHERE rules.enabled), '[]'::jsonb) AS "rules!",
            COALESCE((SELECT jsonb_object_agg(name, script) FROM project_flag_modules), '{}'::jsonb) AS "modules!"
    "#).fetch_one(&mut *transaction).await.context("freezing staging project flag content")?;
    let snapshot = crate::workflow::project_flag::run::RunSnapshot {
        rules: serde_json::from_value(row.rules.clone())
            .context("decoding staging rules")?,
        modules: serde_json::from_value(row.modules.clone())
            .context("decoding staging modules")?,
    };
    let hash = snapshot.content_hash()?.to_hex().to_string();

    sqlx::query_scalar!(r#"
        INSERT INTO project_flag_rulesets (id, content_hash, rules, modules, created_by)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (content_hash) DO SELECT
        RETURNING id
    "#, uuid::Uuid::now_v7(), hash, row.rules, row.modules, user_id.0)
        .fetch_one(&mut *transaction).await.context("persisting immutable project flag ruleset")
}

#[cfg(test)]
mod decision_question_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_named_questions_and_requires_explicit_safe_context() {
        for (question, fields, valid) in [
            (
                "Question?",
                json!(["title", "summary", "description", "links"]),
                true,
            ),
            ("  ", json!(["title"]), false),
            ("Question?", json!([]), false),
        ] {
            let params: ProjectRuleParams = serde_json::from_value(json!({
                "expression": "[]",
                "decision_questions": {"named_answer": {"question": question, "include_context": fields}},
            })).unwrap();
            let result = params.validate_decision_questions();
            assert_eq!(result.is_ok(), valid);
            if let Err(error) = result {
                assert!(error.to_string().contains("named_answer"));
            }
        }
        for value in [
            json!({"question": "Q", "include_context": ["users"]}),
            json!({"question": "Q", "include_context": ["Title"]}),
            json!({"question": "Q"}),
            json!("legacy prompt"),
        ] {
            assert!(serde_json::from_value::<DecisionQuestion>(value).is_err());
        }
    }
}
