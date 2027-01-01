use std::collections::HashMap;

use actix_web::{HttpRequest, query, web};
use ariadne::ids::UserId;
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use xredis::RedisPool;

use super::{
    ChangeSource, ModerationProjectsQuery, ModerationQueueProject, QueueOrder,
    SubmissionKind, listed_version_statuses, normalize_optional_string,
    project_filter, row_to_queue_project,
};
use crate::{
    auth::get_user_from_headers,
    database::{
        ReadOnlyPgPool,
        models::{DBProjectId, DBUser, DBUserId},
    },
    models::{
        ids::ProjectId, pats::Scopes, projects::ReviewOutcome, users::User,
    },
    queue::session::AuthQueue,
    routes::ApiError,
    util::error::Context,
};

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(query_recently_changed);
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
    /// Every moderator who made a project's latest review change since `changed_since`,
    /// keyed by user ID, whatever the other filters. Covers every `changed_by` in `projects`.
    #[serde(default)]
    pub users: HashMap<UserId, User>,
}

/// Query projects whose review outcome changed recently. Uses the project
/// history log so re-reviews are included and automatic changes can be
/// distinguished from manual ones. `query` searches the same project fields as the queue.
#[query("/recently-changed")]
async fn query_recently_changed(
    req: HttpRequest,
    query: web::Json<ModerationProjectsQuery>,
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
    let newest = query.order == QueueOrder::NewestFirst;
    let types: Vec<String> =
        query.project_types.into_iter().map(|t| t.0).collect();
    let submission = query.submission_kind.map(|kind| match kind {
        SubmissionKind::New => "new",
        SubmissionKind::Resubmission => "resubmission",
    });
    let tech_review = query.tech_review.in_tech_review();
    let search = normalize_optional_string(query.query.as_deref());
    let changed_by: Vec<i64> = query
        .changed_by
        .iter()
        .map(|&id| DBUserId::from(id).0)
        .collect();
    let (project_ids, project_slugs) = project_filter(&query.project_ids);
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
        ), candidates AS (
            SELECT c.*, m.name, m.slug, m.summary, m.description, m.organization_id, m.team_id,
                CASE WHEN jsonb_typeof(m.components -> 'minecraft_server') = 'object'
                    THEN array_append(array_remove(COALESCE(t.types, ARRAY[]::text[]), 'modpack'), 'minecraft_java_server')
                    ELSE COALESCE(t.types, ARRAY[]::text[]) END AS project_types
            FROM changes c
            INNER JOIN mods m ON m.id = c.id
            LEFT JOIN LATERAL (
                SELECT array_agg(DISTINCT pt.name::text) AS types
                FROM versions v
                JOIN loaders_versions lv ON lv.version_id = v.id
                JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.mod_id = m.id AND v.status = ANY($4)
            ) t ON true
            WHERE ($2::text IS NULL OR c.change_source = $2)
                AND ($7::text IS NULL OR c.to_outcome = $7)
                AND ($9::text IS NULL
                    OR ($9 = 'new' AND m.queued = m.initial_queued)
                    OR ($9 = 'resubmission' AND m.queued > m.initial_queued))
                AND (cardinality($10::text[]) = 0 OR EXISTS (
                    SELECT 1 FROM project_flags f WHERE f.project_id = m.id
                        AND (f.active OR (f.what->>'retain_when_resolved')::boolean = true)
                        AND f.what->>'key' = ANY($10)
                ))
                AND (cardinality($14::bigint[]) = 0 OR c.changed_by = ANY($14))
                AND (cardinality($16::text[]) = 0
                    OR m.id = ANY($15::bigint[]) OR LOWER(m.slug) = ANY($16))
                AND ($11::bool IS NULL OR EXISTS (
                    SELECT 1 FROM delphi_tech_review_queue queued
                    WHERE queued.project_id = m.id
                ) = $11)
        ), reviewers AS (
            SELECT COALESCE(array_agg(DISTINCT changed_by), ARRAY[]::bigint[]) AS ids
            FROM changes WHERE changed_by IS NOT NULL
        ), filtered AS (
            SELECT * FROM candidates c
            WHERE (cardinality($12::text[]) = 0 OR c.project_types && $12)
                AND ($13::text IS NULL
                    OR c.name ILIKE '%' || $13 || '%'
                    OR c.slug ILIKE '%' || $13 || '%'
                    OR c.summary ILIKE '%' || $13 || '%'
                    OR c.description ILIKE '%' || $13 || '%'
                    OR EXISTS (
                        SELECT 1 FROM organizations o
                        WHERE o.id = c.organization_id AND o.name ILIKE '%' || $13 || '%'
                    )
                    OR (c.organization_id IS NULL AND (
                        SELECT u.username
                        FROM team_members tm JOIN users u ON u.id = tm.user_id
                        WHERE tm.team_id = c.team_id AND tm.is_owner
                        ORDER BY tm.ordering ASC LIMIT 1
                    ) ILIKE '%' || $13 || '%')
                    OR EXISTS (
                        SELECT 1 FROM unnest(c.project_types) AS searched(project_type)
                        WHERE searched.project_type ILIKE '%' || $13 || '%'
                    ))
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
                reviewers.ids AS "reviewer_ids!",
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
        CROSS JOIN reviewers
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
        submission,
        &query.project_flags,
        tech_review,
        &types,
        search,
        &changed_by,
        &project_ids,
        &project_slugs,
    )
    .fetch_all(&***ro_pool)
    .await
    .internal_context("querying recently changed projects")?;
    let total = rows.first().map_or(0, |row| row.total_count);
    let reviewer_ids = rows
        .first()
        .map(|row| row.reviewer_ids.clone())
        .unwrap_or_default();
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
            users: HashMap::new(),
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
    let reviewer_ids =
        reviewer_ids.into_iter().map(DBUserId).collect::<Vec<_>>();
    let users = if reviewer_ids.is_empty() {
        HashMap::new()
    } else {
        DBUser::get_many_ids(&reviewer_ids, &***ro_pool, &redis)
            .await
            .internal_context("fetching users from database")?
            .into_iter()
            .map(|user| (UserId::from(user.id), User::from(user)))
            .collect()
    };
    Ok(web::Json(RecentlyChangedResponse {
        total,
        projects: Some(projects),
        ids: None,
        users,
    }))
}
