use actix_web::{HttpRequest, query, web};
use chrono::{DateTime, Utc};
use xredis::RedisPool;

use super::{
    ModerationQueueProject, TechReviewFilter, default_count,
    listed_version_statuses, row_to_queue_project,
};
use crate::{
    auth::get_user_from_headers,
    database::{ReadOnlyPgPool, models::DBProjectId},
    models::{ids::ProjectId, pats::Scopes},
    queue::session::AuthQueue,
    routes::ApiError,
    util::error::Context,
    workflow::project_flag::approve::ScheduledOutcome,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(query_queue);
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(default)]
pub struct QueryQueue {
    pub queue_kind: QueueKind,
    pub project_types: Vec<ProjectType>,
    pub submission_kind: Option<SubmissionKind>,
    pub project_flags: Vec<String>,
    pub tech_review: TechReviewFilter,
    pub order: QueueOrder,
    /// Number of projects to return; defaults to 100. Zero returns every matching project.
    #[serde(default = "default_count")]
    pub limit: u16,
    pub offset: u32,
    /// Return only the project IDs instead of full cards, to minimize the response size.
    #[serde(default)]
    pub only_ids: bool,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(transparent)]
pub struct ProjectType(pub String);

#[derive(Debug, Default, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueueKind {
    #[default]
    InReview,
    ScheduledForApproval,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionKind {
    New,
    Resubmission,
}

#[derive(Debug, Default, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueueOrder {
    #[default]
    OldestFirst,
    NewestFirst,
}

impl Default for QueryQueue {
    fn default() -> Self {
        Self {
            queue_kind: QueueKind::default(),
            project_types: Vec::new(),
            submission_kind: None,
            project_flags: Vec::new(),
            tech_review: TechReviewFilter::default(),
            order: QueueOrder::default(),
            limit: default_count(),
            offset: 0,
            only_ids: false,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QueueProject {
    #[serde(flatten)]
    pub project: ModerationQueueProject,
    /// When the scheduled outcome is due, if the review has one.
    pub scheduled_for: Option<DateTime<Utc>>,
    /// Outcome the review is scheduled to receive automatically.
    pub scheduled_outcome: Option<ScheduledOutcome>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QueueResponse {
    pub total: i64,
    /// Full project cards. Omitted when `only_ids` is requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects: Option<Vec<QueueProject>>,
    /// Project IDs only. Omitted unless `only_ids` is requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<ProjectId>>,
}

/// Query moderation cards. Empty filter lists select all; entries within each list are ORed.
/// Scheduled outcomes and deadlines come from the current review's outcome schedule; the
/// scheduled-for-approval queue only lists reviews scheduled to be approved.
#[query("/queue")]
async fn query_queue(
    req: HttpRequest,
    query: web::Json<QueryQueue>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<QueueResponse>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    let query = query.into_inner();
    let only_ids = query.only_ids;
    let limit = (query.limit != 0).then(|| i64::from(query.limit));
    let scheduled = matches!(query.queue_kind, QueueKind::ScheduledForApproval);
    let types: Vec<String> =
        query.project_types.into_iter().map(|t| t.0).collect();
    let submission = query.submission_kind.map(|kind| match kind {
        SubmissionKind::New => "new",
        SubmissionKind::Resubmission => "resubmission",
    });
    let tech_review = query.tech_review.in_tech_review();
    let newest = matches!(query.order, QueueOrder::NewestFirst);
    let statuses = listed_version_statuses();
    let rows = sqlx::query!(
        r#"
        WITH schedules AS (
            SELECT s.project_id AS id, s.scheduled_for, s.outcome AS scheduled_outcome
            FROM project_scheduled_outcomes s
            JOIN mods m ON m.id = s.project_id
            WHERE s.outcome IS NOT NULL AND NOT s.blocked AND s.scheduled_for IS NOT NULL
                AND s.queued IS NOT DISTINCT FROM m.queued
        ), candidates AS (
            SELECT m.*, s.scheduled_for, s.scheduled_outcome,
                CASE WHEN jsonb_typeof(m.components -> 'minecraft_server') = 'object'
                    THEN array_append(array_remove(COALESCE(t.types, ARRAY[]::text[]), 'modpack'), 'minecraft_java_server')
                    ELSE COALESCE(t.types, ARRAY[]::text[]) END AS project_types
            FROM mods m
            LEFT JOIN schedules s ON s.id = m.id
            LEFT JOIN LATERAL (
                SELECT array_agg(DISTINCT pt.name::text) AS types
                FROM versions v
                JOIN loaders_versions lv ON lv.version_id = v.id
                JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.mod_id = m.id AND v.status = ANY($2)
            ) t ON true
            WHERE m.in_review AND (NOT $1::boolean OR s.scheduled_outcome = 'approved')
                AND ($3::text IS NULL
                    OR ($3 = 'new' AND m.queued = m.initial_queued)
                    OR ($3 = 'resubmission' AND m.queued > m.initial_queued))
                AND (cardinality($4::text[]) = 0 OR EXISTS (
                    SELECT 1 FROM project_flags f WHERE f.project_id = m.id
                        AND (f.active OR (f.what->>'retain_when_resolved')::boolean = true)
                        AND f.what->>'key' = ANY($4)
                ))
                AND ($10::bool IS NULL OR EXISTS (
                    SELECT 1 FROM delphi_tech_review_queue queued
                    WHERE queued.project_id = m.id
                ) = $10)
        ), filtered AS (
            SELECT *, CASE WHEN $1 THEN scheduled_for ELSE queued END AS sort_time
            FROM candidates
            WHERE cardinality($5::text[]) = 0 OR project_types && $5
        ), total AS (
            SELECT count(*) AS total_count FROM filtered
        ), page AS (
            SELECT * FROM filtered
            ORDER BY CASE WHEN $6 THEN sort_time END DESC NULLS LAST,
                CASE WHEN NOT $6 THEN sort_time END ASC NULLS LAST, id ASC
            LIMIT $7 OFFSET $8
        ), cards AS (
            SELECT p.*, o.name AS organization_name, o.icon_url AS organization_icon_url,
                owner.user_id AS owner_id, owner.username AS owner_name, owner.avatar_url AS owner_icon_url,
                (SELECT count(*) FROM versions v JOIN dependencies d ON d.dependent_id = v.id
                    WHERE v.mod_id = p.id AND d.dependency_file_name IS NOT NULL) AS external_dependencies_count
            FROM page p
            LEFT JOIN organizations o ON o.id = p.organization_id
            LEFT JOIN LATERAL (
                SELECT tm.user_id, u.username, u.avatar_url
                FROM team_members tm JOIN users u ON u.id = tm.user_id
                WHERE tm.team_id = p.team_id AND tm.is_owner
                ORDER BY tm.ordering ASC LIMIT 1
            ) owner ON p.organization_id IS NULL
            WHERE NOT $9
        )
        SELECT total.total_count AS "total_count!",
                page.id AS "id?",
                cards.slug AS "slug?",
                cards.name AS "name?",
                cards.summary AS "summary?",
                cards.icon_url AS "icon_url?",
                cards.visibility AS "visibility?",
                cards.in_review AS "in_review?",
                cards.review_outcome AS "review_outcome?",
                cards.queued AS "queued?",
                cards.initial_queued AS "initial_queued?",
                cards.published AS "published?",
                cards.updated AS "updated?",
                cards.organization_id AS "organization_id?",
                cards.organization_name AS "organization_name?",
                cards.organization_icon_url AS "organization_icon_url?",
                cards.owner_id AS "owner_id?",
                cards.owner_name AS "owner_name?",
                cards.owner_icon_url AS "owner_icon_url?",
                cards.project_types AS "project_types?: Vec<String>",
                cards.external_dependencies_count AS "external_dependencies_count?",
                page.scheduled_for AS "scheduled_for?",
                page.scheduled_outcome AS "scheduled_outcome?"
        FROM total
        LEFT JOIN page ON true
        LEFT JOIN cards ON cards.id = page.id
        ORDER BY CASE WHEN $6 THEN page.sort_time END DESC NULLS LAST,
            CASE WHEN NOT $6 THEN page.sort_time END ASC NULLS LAST, page.id ASC
        "#,
        scheduled, &statuses, submission,
        &query.project_flags, &types, newest,
        limit, i64::from(query.offset), only_ids, tech_review,
    ).fetch_all(&***ro_pool).await.internal_context("querying moderation queue")?;
    let total = rows.first().map_or(0, |row| row.total_count);
    if only_ids {
        let ids = rows
            .into_iter()
            .filter_map(|row| row.id)
            .map(|id| ProjectId::from(DBProjectId(id)))
            .collect();
        return Ok(web::Json(QueueResponse {
            total,
            projects: None,
            ids: Some(ids),
        }));
    }
    let mut projects = Vec::new();
    for row in rows {
        if let Some(project) = row_to_queue_project(
            row.id,
            row.slug,
            row.name,
            row.summary,
            row.icon_url,
            row.visibility,
            row.in_review,
            row.review_outcome,
            row.queued,
            row.initial_queued,
            row.published,
            row.updated,
            row.organization_id,
            row.organization_name,
            row.organization_icon_url,
            row.owner_id,
            row.owner_name,
            row.owner_icon_url,
            row.project_types,
            row.external_dependencies_count,
        )? {
            projects.push(QueueProject {
                project,
                scheduled_for: row.scheduled_for,
                scheduled_outcome: row
                    .scheduled_outcome
                    .as_deref()
                    .and_then(ScheduledOutcome::from_db),
            });
        }
    }
    Ok(web::Json(QueueResponse {
        total,
        projects: Some(projects),
        ids: None,
    }))
}

#[cfg(test)]
mod tests {
    #[actix_rt::test]
    async fn sql_filters_counts_and_sorts_before_pagination() {
        use crate::test::{
            api_v3::ApiV3,
            environment::{TestEnvironment, with_test_environment},
        };
        with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
            for newest in [false, true] {
                for (limit, offset, expected) in [(1_i64, 0_i64, Some(if newest { 2 } else { 1 })), (1, 1, Some(if newest { 1 } else { 2 })), (0, 0, None), (1, 2, None)] {
                    let rows = sqlx::query!(
                        r#"
                        WITH schedules AS (
                            SELECT * FROM UNNEST(ARRAY[1,2,3,4,5,6]::bigint[],
                                ARRAY['2026-01-01','2026-02-01','2025-01-01','2025-01-01','2025-01-01','2025-01-01']::timestamptz[])
                                AS s(id, scheduled_for)
                        ), projects(id, in_review, project_types, submission, flag) AS (
                            VALUES (1::bigint, true, ARRAY['mod'], 'new', 'test'),
                                (2, true, ARRAY['mod'], 'new', 'test'),
                                (3, false, ARRAY['mod'], 'new', 'test'),
                                (4, true, ARRAY['modpack'], 'new', 'test'),
                                (5, true, ARRAY['mod'], 'resubmission', 'test'),
                                (6, true, ARRAY['mod'], 'new', 'other')
                        ), filtered AS (
                            SELECT p.id, s.scheduled_for FROM projects p JOIN schedules s USING (id)
                            WHERE p.in_review AND p.project_types && ARRAY['mod']
                                AND p.submission = 'new' AND p.flag = 'test'
                        ), total AS (
                            SELECT count(*) AS count FROM filtered
                        ), page AS (
                            SELECT * FROM filtered
                            ORDER BY CASE WHEN $1 THEN scheduled_for END DESC,
                                CASE WHEN NOT $1 THEN scheduled_for END ASC, id ASC
                            LIMIT $2 OFFSET $3
                        )
                        SELECT total.count AS "total!", page.id AS "id?"
                        FROM total LEFT JOIN page ON true
                        "#,
                        newest, limit, offset,
                    ).fetch_all(&*env.db.ro_pool).await.unwrap();
                    assert_eq!(rows.len(), 1);
                    assert_eq!(rows[0].total, 2);
                    assert_eq!(rows[0].id, expected);
                }
            }
        }).await;
    }
}
