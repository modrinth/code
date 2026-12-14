use actix_web::{HttpRequest, query, web};
use ariadne::ids::UserId;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use xredis::RedisPool;

use super::queue::QueueOrder;
use super::{
    ModerationQueueProject, default_count, listed_version_statuses,
    row_to_queue_project,
};
use crate::{
    auth::get_user_from_headers,
    database::{
        ReadOnlyPgPool,
        models::{DBProjectId, DBUserId},
    },
    models::{ids::ProjectId, pats::Scopes, projects::ReviewOutcome},
    queue::session::AuthQueue,
    routes::ApiError,
    util::error::Context,
};

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(query_recently_changed);
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(default)]
pub struct QueryRecentlyChanged {
    /// Filter by how the project's review outcome changed. Omit for both.
    pub source: Option<ChangeSource>,
    /// Filter by the review outcome the project changed to. Omit for any.
    pub outcome: Option<ReviewOutcome>,
    /// Only include changes at or after this time. Defaults to 3 days ago.
    pub changed_since: Option<DateTime<Utc>>,
    /// Sort by change time. Defaults to newest first.
    pub order: QueueOrder,
    /// Number of projects to return; defaults to 100. Zero returns every matching project.
    #[serde(default = "default_count")]
    pub limit: u16,
    pub offset: u32,
    /// Return only the project IDs instead of full cards, to minimize the response size.
    #[serde(default)]
    pub only_ids: bool,
}

impl Default for QueryRecentlyChanged {
    fn default() -> Self {
        Self {
            source: None,
            outcome: None,
            changed_since: None,
            order: QueueOrder::NewestFirst,
            limit: default_count(),
            offset: 0,
            only_ids: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSource {
    Auto,
    Manual,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecentlyChangedProject {
    #[serde(flatten)]
    pub project: ModerationQueueProject,
    /// When the project's review outcome most recently changed.
    pub changed_at: DateTime<Utc>,
    /// Review outcome before the change.
    pub from: ReviewOutcome,
    /// Review outcome after the change.
    pub to: ReviewOutcome,
    /// Whether the change was automatic or made manually.
    pub source: ChangeSource,
    /// Moderator who made the change, if it was manual.
    pub changed_by: Option<UserId>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecentlyChangedResponse {
    pub total: i64,
    /// Full project cards. Omitted when `only_ids` is requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects: Option<Vec<RecentlyChangedProject>>,
    /// Project IDs only. Omitted unless `only_ids` is requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<ProjectId>>,
}

/// Query projects whose review outcome changed recently. Uses the project
/// history log so re-reviews are included and automatic changes can be
/// distinguished from manual ones.
#[query("/recently-changed")]
async fn query_recently_changed(
    req: HttpRequest,
    query: web::Json<QueryRecentlyChanged>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<RecentlyChangedResponse>, ApiError> {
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
    let changed_since = query
        .changed_since
        .unwrap_or_else(|| Utc::now() - Duration::days(3));
    let change_source = query.source.map(|source| match source {
        ChangeSource::Auto => "auto",
        ChangeSource::Manual => "by_user",
    });
    let outcome = query.outcome.map(|outcome| outcome.as_str());
    let newest = matches!(query.order, QueueOrder::NewestFirst);
    let statuses = listed_version_statuses();
    let rows = sqlx::query!(
        r#"
        WITH changes AS (
            SELECT DISTINCT ON (h.project_id)
                h.project_id AS id,
                h.occurred_at AS changed_at,
                h.done_by AS changed_by,
                h.delta ->> 'from' AS from_outcome,
                h.delta ->> 'to' AS to_outcome,
                COALESCE(
                    h.delta -> 'reason' ->> 'type',
                    CASE WHEN h.done_by IS NULL THEN 'auto' ELSE 'by_user' END
                ) AS change_source
            FROM project_history h
            WHERE h.delta ->> 'kind' = 'change_review_outcome'
                AND h.occurred_at >= $1
            ORDER BY h.project_id, h.occurred_at DESC, h.id DESC
        ), filtered AS (
            SELECT c.*
            FROM changes c
            INNER JOIN mods m ON m.id = c.id
            WHERE ($2::text IS NULL OR c.change_source = $2)
                AND ($7::text IS NULL OR c.to_outcome = $7)
        ), total AS (
            SELECT count(*) AS total_count FROM filtered
        ), page AS (
            SELECT * FROM filtered
            ORDER BY CASE WHEN $3 THEN changed_at END DESC,
                CASE WHEN NOT $3 THEN changed_at END ASC, id ASC
            LIMIT $5 OFFSET $6
        ), cards AS (
            SELECT m.id, m.slug, m.name, m.summary, m.icon_url, m.visibility, m.in_review,
                m.review_outcome, m.queued, m.initial_queued, m.published, m.updated,
                m.organization_id,
                CASE WHEN jsonb_typeof(m.components -> 'minecraft_server') = 'object'
                    THEN array_append(array_remove(COALESCE(t.types, ARRAY[]::text[]), 'modpack'), 'minecraft_java_server')
                    ELSE COALESCE(t.types, ARRAY[]::text[]) END AS project_types,
                o.name AS organization_name, o.icon_url AS organization_icon_url,
                owner.user_id AS owner_id, owner.username AS owner_name, owner.avatar_url AS owner_icon_url,
                (SELECT count(*) FROM versions v JOIN dependencies d ON d.dependent_id = v.id
                    WHERE v.mod_id = p.id AND d.dependency_file_name IS NOT NULL) AS external_dependencies_count
            FROM page p
            INNER JOIN mods m ON m.id = p.id
            LEFT JOIN LATERAL (
                SELECT array_agg(DISTINCT pt.name::text) AS types
                FROM versions v
                JOIN loaders_versions lv ON lv.version_id = v.id
                JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.mod_id = m.id AND v.status = ANY($4)
            ) t ON true
            LEFT JOIN organizations o ON o.id = m.organization_id
            LEFT JOIN LATERAL (
                SELECT tm.user_id, u.username, u.avatar_url
                FROM team_members tm JOIN users u ON u.id = tm.user_id
                WHERE tm.team_id = m.team_id AND tm.is_owner
                ORDER BY tm.ordering ASC LIMIT 1
            ) owner ON m.organization_id IS NULL
            WHERE NOT $8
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
                page.changed_at AS "changed_at?",
                page.changed_by AS "changed_by?",
                page.from_outcome AS "from_outcome?",
                page.to_outcome AS "to_outcome?",
                page.change_source AS "change_source?"
        FROM total
        LEFT JOIN page ON true
        LEFT JOIN cards ON cards.id = page.id
        ORDER BY CASE WHEN $3 THEN page.changed_at END DESC,
            CASE WHEN NOT $3 THEN page.changed_at END ASC, page.id ASC
        "#,
        changed_since,
        change_source,
        newest,
        &statuses,
        limit,
        i64::from(query.offset),
        outcome,
        only_ids,
    )
    .fetch_all(&***ro_pool)
    .await
    .internal_context("querying recently changed projects")?;
    let total = rows.first().map_or(0, |row| row.total_count);
    if only_ids {
        let ids = rows
            .into_iter()
            .filter_map(|row| row.id)
            .map(|id| ProjectId::from(DBProjectId(id)))
            .collect();
        return Ok(web::Json(RecentlyChangedResponse {
            total,
            projects: None,
            ids: Some(ids),
        }));
    }
    let mut projects = Vec::new();
    for row in rows {
        let changed_at = row.changed_at;
        let changed_by = row.changed_by;
        let from_outcome = row.from_outcome;
        let to_outcome = row.to_outcome;
        let change_source = row.change_source;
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
            let from = from_outcome
                .internal_context("missing `from` in recently changed row")?;
            let to = to_outcome
                .internal_context("missing `to` in recently changed row")?;
            projects.push(RecentlyChangedProject {
                project,
                changed_at: changed_at.internal_context(
                    "missing `changed_at` in recently changed row",
                )?,
                from: ReviewOutcome::from_string(&from),
                to: ReviewOutcome::from_string(&to),
                source: if change_source.as_deref() == Some("auto") {
                    ChangeSource::Auto
                } else {
                    ChangeSource::Manual
                },
                changed_by: changed_by.map(|id| DBUserId(id).into()),
            });
        }
    }
    Ok(web::Json(RecentlyChangedResponse {
        total,
        projects: Some(projects),
        ids: None,
    }))
}
