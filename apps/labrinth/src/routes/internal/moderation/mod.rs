use super::ApiError;
use crate::auth::get_user_from_headers;
use crate::database;
use crate::database::models::moderation_external_item;
use crate::database::models::moderation_lock_item::ModerationLockWithUser;
use crate::database::models::{
    DBModerationLock, DBOrganization, DBOrganizationId, DBProject, DBProjectId,
    DBUserId,
};
use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models::ids::{OrganizationId, ProjectId};
use crate::models::projects::{
    ProjectVisibility, ReviewOutcome, VersionStatus,
};
use crate::queue::moderation::{ApprovalType, IdentifiedFile, MissingMetadata};
use crate::queue::session::AuthQueue;
use crate::routes::v3::organizations::OrganizationIds;
use crate::routes::v3::users::UserIds;
use crate::util::error::ApiContext as _;
use crate::util::error::Context;
use crate::workflow::project_flag::approve::ScheduledOutcome;
use crate::{auth::get_user_from_bearer_token, models::pats::Scopes};
use actix_web::{HttpRequest, delete, get, post, web};
use anyhow::anyhow;
use ariadne::ids::base62_impl::parse_base62;
use ariadne::ids::{UserId, random_base62};
use chrono::{DateTime, Utc};
use futures_util::future::try_join_all;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use xredis::RedisPool;

pub mod copyright_archives;
pub mod external_license;
mod ownership;
pub mod project_flag;
mod queue;
mod recently_changed;
pub mod tech_review;
pub mod user_restrictions;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.configure(user_restrictions::config)
        .configure(copyright_archives::config)
        .service(get_projects)
        .configure(queue::config)
        .configure(recently_changed::config)
        .service(get_project_auto_approve)
        .service(cancel_project_auto_approve)
        .service(get_auto_approve_queue)
        .service(get_project_ids)
        .service(get_project_meta)
        .service(set_project_meta)
        .service(acquire_lock)
        .service(override_lock)
        .service(get_lock_status)
        .service(get_lock_statuses)
        .service(release_lock)
        .service(release_lock_beacon)
        .service(delete_all_locks)
        .service(get_user_project_by_status)
        .service(get_users_project_by_status)
        .service(get_organization_project_by_status)
        .service(get_organizations_project_by_status)
        .service(
            utoipa_actix_web::scope::scope("/project-flag")
                .configure(project_flag::config),
        )
        .service(web::scope("/tech-review").configure(tech_review::config))
        .service(
            web::scope("/external-license").configure(external_license::config),
        );
}

/// Explain current automatic approval checks without scanning or changing project state.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("id" = ProjectId, Path)),
    responses((status = OK, body = crate::routes::v3::projects::mutation::AutoApprovalDiagnostics), (status = NOT_FOUND))
)]
#[get("/project-auto-approve/{id}")]
pub async fn get_project_auto_approve(
    req: HttpRequest,
    path: web::Path<String>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<
    web::Json<crate::routes::v3::projects::mutation::AutoApprovalDiagnostics>,
    ApiError,
> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    let project_id = serde_json::from_value::<ProjectId>(
        serde_json::Value::String(path.into_inner()),
    )
    .ok()
    .not_found_context("project not found")?;
    let mut diagnostics =
        crate::routes::v3::projects::mutation::auto_approval_diagnostics(
            project_id.into(),
            &ro_pool,
            &redis,
        )
        .await?;
    diagnostics.schedule = crate::workflow::project_flag::approve::status(
        project_id.into(),
        &ro_pool,
    )
    .await
    .internal_context("reading approval schedule")?;
    diagnostics.can_auto_approve &= !diagnostics
        .schedule
        .as_ref()
        .is_some_and(|state| state.blocked);
    Ok(web::Json(diagnostics))
}

/// Cancel scheduled review outcomes (automatic approval or withhold) for the
/// rest of the current review.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("id" = ProjectId, Path)),
    responses((status = OK, body = crate::workflow::project_flag::approve::OutcomeSchedule), (status = CONFLICT), (status = NOT_FOUND))
)]
#[post("/project-auto-approve/{id}/cancel")]
pub async fn cancel_project_auto_approve(
    req: HttpRequest,
    path: web::Path<ProjectId>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<
    web::Json<crate::workflow::project_flag::approve::OutcomeSchedule>,
    ApiError,
> {
    cancel_auto_approval(req, path.into_inner(), &pool, &redis, &session_queue)
        .await
        .map(web::Json)
}

async fn cancel_auto_approval(
    req: HttpRequest,
    project_id: ProjectId,
    pool: &PgPool,
    redis: &RedisPool,
    session_queue: &AuthQueue,
) -> Result<crate::workflow::project_flag::approve::OutcomeSchedule, ApiError> {
    let actor = get_user_from_headers(
        &req,
        pool,
        redis,
        session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting approval cancellation operation")?;
    let id = DBProjectId::from(project_id);
    let in_review = sqlx::query_scalar!(
        r#"SELECT in_review FROM mods WHERE id = $1 FOR UPDATE"#,
        id.0
    )
    .fetch_optional(&mut transaction)
    .await
    .internal_context("locking project approval")?
    .not_found_context("project not found")?;
    if !in_review {
        return Err(ApiError::Conflict(anyhow!(
            "project is no longer in review"
        )));
    }
    let (newly_blocked, state) =
        crate::workflow::project_flag::approve::block(id, &mut transaction)
            .await
            .internal_context("blocking project scheduled outcomes")?;
    if newly_blocked {
        DBProject::record_history(
            id,
            Some(actor.user.id.into()),
            crate::models::v3::projects::ProjectDelta::AutoApprovalCancelled,
            &mut transaction,
        )
        .await
        .internal_context("recording approval cancellation")?;
    }
    transaction
        .commit()
        .await
        .internal_context("committing approval cancellation history")?;
    Ok(state)
}

/// List the scheduled review outcome of every project in review which has one.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = Vec<crate::workflow::project_flag::approve::OutcomeSchedule>))
)]
#[get("/project-auto-approve")]
pub async fn get_auto_approve_queue(
    req: HttpRequest,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<
    web::Json<Vec<crate::workflow::project_flag::approve::OutcomeSchedule>>,
    ApiError,
> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    Ok(web::Json(
        crate::workflow::project_flag::approve::list(&ro_pool)
            .await
            .internal_context("listing approval schedules")?,
    ))
}

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TechReviewFilter {
    /// Only projects currently in the technical review queue.
    Only,
    /// Exclude projects currently in the technical review queue.
    Exclude,
    /// Include projects regardless of technical review queue membership.
    #[default]
    Including,
}

impl TechReviewFilter {
    pub fn in_tech_review(self) -> Option<bool> {
        match self {
            Self::Only => Some(true),
            Self::Exclude => Some(false),
            Self::Including => None,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(transparent)]
pub struct ProjectType(pub String);

/// Which moderation queue to query.
#[derive(Clone, Debug, Default, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QueueKind {
    /// Every project in review.
    #[default]
    InReview,
    /// Projects in review whose current review has a scheduled outcome.
    Scheduled {
        /// Scheduled outcomes to include; empty includes every outcome.
        #[serde(default)]
        outcomes: Vec<ScheduledOutcome>,
    },
}

#[derive(Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionKind {
    New,
    Resubmission,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Deserialize,
    Serialize,
    PartialEq,
    Eq,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum QueueOrder {
    OldestFirst,
    #[default]
    NewestFirst,
}

/// Sort order for the moderation queue. Ties fall back to queued time, then project ID.
#[derive(
    Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum QueueSort {
    /// Oldest submission first.
    QueuedAsc,
    /// Newest submission first.
    QueuedDesc,
    /// Oldest first submission first.
    FirstSubmittedAsc,
    /// Newest first submission first.
    FirstSubmittedDesc,
    /// Scheduled outcome due soonest first. Only for the scheduled queue.
    ScheduledForAsc,
    /// Scheduled outcome due latest first. Only for the scheduled queue.
    ScheduledForDesc,
    /// Fewest flags first.
    FlagsAsc,
    /// Most flags first.
    FlagsDesc,
}

impl QueueSort {
    /// The value the queue is sorted by.
    pub fn key(self) -> &'static str {
        match self {
            Self::QueuedAsc | Self::QueuedDesc => "queued",
            Self::FirstSubmittedAsc | Self::FirstSubmittedDesc => {
                "first_submitted"
            }
            Self::ScheduledForAsc | Self::ScheduledForDesc => "scheduled_for",
            Self::FlagsAsc | Self::FlagsDesc => "flags",
        }
    }

    pub fn descending(self) -> bool {
        matches!(
            self,
            Self::QueuedDesc
                | Self::FirstSubmittedDesc
                | Self::ScheduledForDesc
                | Self::FlagsDesc
        )
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSource {
    Auto,
    Manual,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct ModerationProjectsQuery {
    /// Filter by how the project's review outcome changed. Only used by recently changed.
    pub source: Option<ChangeSource>,
    /// Filter by the review outcome the project changed to. Only used by recently changed.
    pub outcome: Option<ReviewOutcome>,
    /// Only include changes at or after this time. Only used by recently changed. Defaults to 3 days ago.
    pub changed_since: Option<DateTime<Utc>>,
    /// Only include changes made by these moderators; empty includes every change.
    /// Only used by recently changed.
    pub changed_by: Vec<UserId>,
    /// Only include these projects. Each entry may be a project ID or slug, as with
    /// `GET /v3/projects?ids=`; empty includes every project.
    pub project_ids: Vec<String>,
    /// Queue to query. Only used by the queue endpoint.
    pub queue: QueueKind,
    /// Text to search for in the project's name, slug, summary, description, owner,
    /// organization or project types.
    pub query: Option<String>,
    pub project_types: Vec<ProjectType>,
    pub submission_kind: Option<SubmissionKind>,
    pub project_flags: Vec<String>,
    pub tech_review: TechReviewFilter,
    /// Sort order by change time. Only used by recently changed. Defaults to newest first.
    pub order: QueueOrder,
    /// Sort order. Only used by the queue endpoint. Defaults to `scheduled_for_asc` for the
    /// scheduled queue and `queued_asc` otherwise.
    pub sort: Option<QueueSort>,
    /// Number of projects to return; defaults to 100. Zero returns every matching project.
    #[serde(default = "default_count")]
    pub limit: u16,
    pub offset: u32,
    /// Return only the project IDs instead of full cards, to minimize the response size.
    #[serde(default)]
    pub only_ids: bool,
}

impl Default for ModerationProjectsQuery {
    fn default() -> Self {
        Self {
            source: None,
            outcome: None,
            changed_since: None,
            changed_by: Vec::new(),
            project_ids: Vec::new(),
            queue: QueueKind::default(),
            query: None,
            project_types: Vec::new(),
            submission_kind: None,
            project_flags: Vec::new(),
            tech_review: TechReviewFilter::default(),
            order: QueueOrder::default(),
            sort: None,
            limit: default_count(),
            offset: 0,
            only_ids: false,
        }
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct ProjectsRequestOptions {
    /// How many projects to fetch.
    #[serde(default = "default_count")]
    pub count: u16,
    /// How many projects to skip.
    #[serde(default)]
    pub offset: u32,
    /// Whether to filter by modpacks that have external dependencies.
    #[serde(default)]
    pub has_external_dependencies: Option<bool>,
    /// Filter by technical review queue membership. Defaults to `including`.
    #[serde(default)]
    pub tech_review: TechReviewFilter,
    /// Text query to search against project and owner fields.
    #[serde(default)]
    pub query: Option<String>,
    /// Project type to filter by. Use `none` for projects without a type.
    #[serde(default)]
    pub project_type: Option<String>,
    /// Sort order for the moderation queue.
    #[serde(default)]
    pub sort: Option<ModerationProjectsSort>,
}

fn default_count() -> u16 {
    100
}

const MAX_PROJECTS_PER_PAGE: u16 = 200;

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, utoipa::ToSchema, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ModerationProjectsSort {
    #[default]
    Oldest,
    Newest,
    OldestInitial,
    MostExternalDeps,
    LeastExternalDeps,
}

impl ModerationProjectsSort {
    fn as_str(self) -> &'static str {
        match self {
            Self::Oldest => "oldest",
            Self::Newest => "newest",
            Self::OldestInitial => "oldest_initial",
            Self::MostExternalDeps => "most_external_deps",
            Self::LeastExternalDeps => "least_external_deps",
        }
    }
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ModerationProjectsResponse {
    pub total: i64,
    pub projects: Vec<ModerationQueueProject>,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ModerationProjectIdsResponse {
    pub ids: Vec<ProjectId>,
}

/// Lightweight project information for the moderation queue index.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ModerationQueueProject {
    pub id: ProjectId,
    pub slug: Option<String>,
    pub name: String,
    pub summary: String,
    pub icon_url: Option<String>,
    pub visibility: ProjectVisibility,
    pub in_review: bool,
    pub review_outcome: ReviewOutcome,
    pub effective_visibility: ProjectVisibility,
    pub queued: Option<DateTime<Utc>>,
    pub initial_queued: Option<DateTime<Utc>>,
    pub published: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    pub project_types: Vec<String>,
    /// Who owns the project.
    pub ownership: Ownership,
    /// How many external file dependencies the project has.
    pub external_dependencies_count: i64,
}

/// Fetched information on who owns a project.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Ownership {
    /// Project is owned by a team, and this is the team owner.
    User {
        /// ID of the team owner.
        id: UserId,
        /// Name of the team owner.
        name: String,
        /// URL of the team owner's icon.
        icon_url: Option<String>,
    },
    /// Project is owned by an organization.
    Organization {
        /// ID of the organization.
        id: OrganizationId,
        /// Name of the organization.
        name: String,
        /// URL of the organization's icon.
        icon_url: Option<String>,
    },
}

/// Response for lock status check
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LockStatusResponse {
    /// Whether the project is currently locked
    pub locked: bool,
    /// Whether the requesting user holds the lock
    pub is_own_lock: bool,
    /// Information about who holds the lock (if locked)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_by: Option<LockedByUser>,
    /// When the lock was acquired
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_at: Option<DateTime<Utc>>,
    /// When the lock expires
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// Whether the lock has expired
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expired: Option<bool>,
}

/// Information about the moderator holding the lock
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LockedByUser {
    /// User ID (base62 encoded)
    pub id: String,
    /// Username
    pub username: String,
    /// Avatar URL
    pub avatar_url: Option<String>,
}

/// Response for successful lock acquisition
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LockAcquireResponse {
    /// Whether lock was successfully acquired
    pub success: bool,
    /// Whether the requesting user holds the lock (true when success is true)
    pub is_own_lock: bool,
    /// If blocked, info about who holds the lock
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_by: Option<LockedByUser>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked_at: Option<DateTime<Utc>>,
    /// When the lock expires (present whether acquired or blocked)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expired: Option<bool>,
}

/// Response for lock release
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LockReleaseResponse {
    pub success: bool,
}

/// Response for deleting all locks
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DeleteAllLocksResponse {
    pub deleted_count: u64,
}

/// List projects in the moderation queue.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    params(
		("count" = Option<u16>, Query),
		("offset" = Option<u32>, Query),
		("has_external_dependencies" = Option<bool>, Query),
		("tech_review" = Option<TechReviewFilter>, Query),
		("query" = Option<String>, Query),
		("project_type" = Option<String>, Query),
		("sort" = Option<ModerationProjectsSort>, Query)
	),
    responses((status = OK, body = ModerationProjectsResponse))
)]
#[get("/projects")]
pub async fn get_projects(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    request_opts: web::Query<ProjectsRequestOptions>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ModerationProjectsResponse>, ApiError> {
    get_projects_internal(req, pool, redis, request_opts, session_queue).await
}

pub async fn get_projects_internal(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    request_opts: web::Query<ProjectsRequestOptions>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ModerationProjectsResponse>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let request_opts = request_opts.into_inner();
    let query = normalize_optional_string(request_opts.query.as_deref());
    let project_type =
        normalize_optional_string(request_opts.project_type.as_deref());
    let sort = request_opts.sort.unwrap_or_default().as_str();
    let listed_version_statuses = listed_version_statuses();
    let count = request_opts.count.min(MAX_PROJECTS_PER_PAGE) as i64;
    let offset = request_opts.offset as i64;
    let tech_review = request_opts.tech_review.in_tech_review();
    let needs_filtered_queue = query.is_some()
        || project_type.is_some()
        || request_opts.has_external_dependencies.is_some()
        || matches!(sort, "most_external_deps" | "least_external_deps");

    let (total, projects) = if needs_filtered_queue {
        let project_rows = sqlx::query!(
            r#"
            WITH moderation_projects AS (
                SELECT
                    m.id,
                    m.slug,
                    m.name,
                    m.summary,
                    m.description,
                    m.queued,
                    m.initial_queued,
                    m.published,
                    m.organization_id,
                    m.team_id,
                    m.components
                FROM mods m
                WHERE
                    m.in_review = $1
                    AND (
                        $9::bool IS NULL
                        OR EXISTS (
                            SELECT 1
                            FROM delphi_tech_review_queue trq
                            WHERE trq.project_id = m.id
                        ) = $9
                    )
            ),
            external_dependencies AS (
                SELECT
                    v.mod_id,
                    COUNT(*) AS external_dependencies_count
                FROM versions v
                INNER JOIN moderation_projects mp ON mp.id = v.mod_id
                INNER JOIN dependencies d ON d.dependent_id = v.id
                WHERE d.dependency_file_name IS NOT NULL
                GROUP BY v.mod_id
            ),
            version_project_types AS (
                SELECT
                    v.mod_id,
                    ARRAY_AGG(DISTINCT pt.name::text) FILTER (WHERE pt.name IS NOT NULL) AS project_types
                FROM versions v
                INNER JOIN moderation_projects mp ON mp.id = v.mod_id
                INNER JOIN loaders_versions lv ON v.id = lv.version_id
                INNER JOIN loaders l ON lv.loader_id = l.id
                INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = l.id
                INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.status = ANY($2)
                GROUP BY v.mod_id
            ),
            queue_projects AS (
                SELECT
                    mp.id,
                    mp.slug,
                    mp.name,
                    mp.summary,
                    mp.description,
                    mp.queued,
                    mp.initial_queued,
                    mp.published,
                    search_organization.name AS organization_name,
                    search_owner.username AS owner_name,
                    CASE
                        WHEN jsonb_typeof(mp.components -> 'minecraft_server') = 'object'
                            THEN ARRAY_APPEND(
                                ARRAY_REMOVE(
                                    COALESCE(vpt.project_types::text[], ARRAY[]::text[]),
                                    'modpack'
                                ),
                                'minecraft_java_server'
                            )
                        ELSE COALESCE(vpt.project_types::text[], ARRAY[]::text[])
                    END AS project_types,
                    COALESCE(ed.external_dependencies_count, 0) AS external_dependencies_count
                FROM moderation_projects mp
                LEFT JOIN organizations search_organization
                    ON search_organization.id = mp.organization_id
                    AND $3::text IS NOT NULL
                LEFT JOIN LATERAL (
                    SELECT
                        u.username
                    FROM team_members tm
                    INNER JOIN users u ON u.id = tm.user_id
                    WHERE tm.team_id = mp.team_id
                        AND tm.is_owner
                    ORDER BY tm.ordering ASC
                    LIMIT 1
                ) search_owner ON $3::text IS NOT NULL
                    AND mp.organization_id IS NULL
                LEFT JOIN external_dependencies ed ON ed.mod_id = mp.id
                LEFT JOIN version_project_types vpt ON vpt.mod_id = mp.id
            ),
            filtered_projects AS (
                SELECT
                    id,
                    queued,
                    initial_queued,
                    published,
                    project_types,
                    external_dependencies_count
                FROM queue_projects
                WHERE
                    (
                        $3::text IS NULL
                        OR name ILIKE '%' || $3 || '%'
                        OR slug ILIKE '%' || $3 || '%'
                        OR summary ILIKE '%' || $3 || '%'
                        OR description ILIKE '%' || $3 || '%'
                        OR owner_name ILIKE '%' || $3 || '%'
                        OR organization_name ILIKE '%' || $3 || '%'
                        OR EXISTS (
                            SELECT 1
                            FROM UNNEST(project_types) AS searched_project_type(project_type)
                            WHERE searched_project_type.project_type ILIKE '%' || $3 || '%'
                        )
                    )
                    AND (
                        $4::text IS NULL
                        OR ($4 = 'none' AND CARDINALITY(project_types) = 0)
                        OR ($4 = 'minecraft_java_server' AND project_types @> ARRAY['minecraft_java_server']::text[])
                        OR ($4 <> 'none' AND $4 <> 'minecraft_java_server' AND
                            project_types[1] = $4
                        )
                    )
                    AND ($5::boolean IS NULL OR (external_dependencies_count > 0) = $5)
            ),
            total AS (
                SELECT COUNT(*) AS total_count FROM filtered_projects
            ),
            page_ids AS (
                SELECT
                    id,
                    queued,
                    initial_queued,
                    published,
                    project_types,
                    external_dependencies_count
                FROM filtered_projects
                ORDER BY
                    CASE WHEN $8 = 'most_external_deps' THEN external_dependencies_count END DESC,
                    CASE WHEN $8 = 'least_external_deps' THEN external_dependencies_count END ASC,
                    CASE WHEN $8 = 'newest' THEN COALESCE(queued, published) END DESC NULLS LAST,
                    CASE WHEN $8 = 'oldest_initial' THEN COALESCE(initial_queued, published) END ASC NULLS LAST,
                    CASE WHEN $8 IN ('oldest', 'most_external_deps', 'least_external_deps') THEN COALESCE(queued, published) END ASC NULLS LAST,
                    id ASC
                OFFSET $7
                LIMIT $6
            ),
            page_projects AS (
                SELECT
                    m.id,
                    m.slug,
                    m.name,
                    m.summary,
                    m.icon_url,
                    m.visibility,
                    m.in_review,
                    m.review_outcome,
                    m.queued,
                    m.initial_queued,
                    m.published,
                    m.updated,
                    m.organization_id,
                    m.team_id,
                    o.name AS organization_name,
                    o.icon_url AS organization_icon_url,
                    owner.user_id AS owner_id,
                    owner.username AS owner_name,
                    owner.avatar_url AS owner_icon_url,
                    page_ids.project_types,
                    page_ids.external_dependencies_count
                FROM page_ids
                INNER JOIN mods m ON m.id = page_ids.id
                LEFT JOIN organizations o ON o.id = m.organization_id
                LEFT JOIN LATERAL (
                    SELECT
                        tm.user_id,
                        u.username,
                        u.avatar_url
                    FROM team_members tm
                    INNER JOIN users u ON u.id = tm.user_id
                    WHERE tm.team_id = m.team_id
                        AND tm.is_owner
                    ORDER BY tm.ordering ASC
                    LIMIT 1
                ) owner ON m.organization_id IS NULL
            )
            SELECT
                total.total_count AS "total_count!",
                page_projects.id AS "id?",
                page_projects.slug AS "slug?",
                page_projects.name AS "name?",
                page_projects.summary AS "summary?",
                page_projects.icon_url AS "icon_url?",
                page_projects.visibility AS "visibility?",
                page_projects.in_review AS "in_review?",
                page_projects.review_outcome AS "review_outcome?",
                page_projects.queued AS "queued?",
                page_projects.initial_queued AS "initial_queued?",
                page_projects.published AS "published?",
                page_projects.updated AS "updated?",
                page_projects.organization_id AS "organization_id?",
                page_projects.organization_name AS "organization_name?",
                page_projects.organization_icon_url AS "organization_icon_url?",
                page_projects.owner_id AS "owner_id?",
                page_projects.owner_name AS "owner_name?",
                page_projects.owner_icon_url AS "owner_icon_url?",
                page_projects.project_types AS "project_types?: Vec<String>",
                page_projects.external_dependencies_count AS "external_dependencies_count?"
            FROM total
            LEFT JOIN page_projects ON true
            ORDER BY
                CASE WHEN $8 = 'most_external_deps' THEN page_projects.external_dependencies_count END DESC,
                CASE WHEN $8 = 'least_external_deps' THEN page_projects.external_dependencies_count END ASC,
                CASE WHEN $8 = 'newest' THEN COALESCE(page_projects.queued, page_projects.published) END DESC NULLS LAST,
                CASE WHEN $8 = 'oldest_initial' THEN COALESCE(page_projects.initial_queued, page_projects.published) END ASC NULLS LAST,
                CASE WHEN $8 IN ('oldest', 'most_external_deps', 'least_external_deps') THEN COALESCE(page_projects.queued, page_projects.published) END ASC NULLS LAST,
                page_projects.id ASC
            "#,
            true,
            &listed_version_statuses,
            query,
            project_type,
            request_opts.has_external_dependencies,
            count,
            offset,
            sort,
            tech_review,
        )
        .fetch_all(&**pool)
        .await
        .internal_context("failed to fetch filtered projects awaiting review")?;

        let total =
            project_rows.first().map(|row| row.total_count).unwrap_or(0);
        let mut projects = Vec::new();
        for row in project_rows {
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
            )
            .api_context("executing `row_to_queue_project`")?
            {
                projects.push(project);
            }
        }

        (total, projects)
    } else {
        let project_rows = sqlx::query!(
            r#"
            WITH filtered_projects AS (
                SELECT
                    m.id,
                    m.queued,
                    m.initial_queued,
                    m.published
                FROM mods m
                WHERE
                    m.in_review = $1
                    AND (
                        $6::bool IS NULL
                        OR EXISTS (
                            SELECT 1
                            FROM delphi_tech_review_queue trq
                            WHERE trq.project_id = m.id
                        ) = $6
                    )
            ),
            total AS (
                SELECT COUNT(*) AS total_count FROM filtered_projects
            ),
            page_ids AS (
                SELECT
                    id,
                    queued,
                    initial_queued,
                    published
                FROM filtered_projects
                ORDER BY
                    CASE WHEN $5 = 'newest' THEN COALESCE(queued, published) END DESC NULLS LAST,
                    CASE WHEN $5 = 'oldest_initial' THEN COALESCE(initial_queued, published) END ASC NULLS LAST,
                    CASE WHEN $5 = 'oldest' THEN COALESCE(queued, published) END ASC NULLS LAST,
                    id ASC
                OFFSET $4
                LIMIT $3
            ),
            page_project_types AS (
                SELECT
                    v.mod_id,
                    ARRAY_AGG(DISTINCT pt.name::text) FILTER (WHERE pt.name IS NOT NULL) AS project_types
                FROM versions v
                INNER JOIN page_ids page ON page.id = v.mod_id
                INNER JOIN loaders_versions lv ON v.id = lv.version_id
                INNER JOIN loaders l ON lv.loader_id = l.id
                INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = l.id
                INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.status = ANY($2)
                GROUP BY v.mod_id
            ),
            page_external_dependencies AS (
                SELECT
                    v.mod_id,
                    COUNT(*) AS external_dependencies_count
                FROM versions v
                INNER JOIN page_ids page ON page.id = v.mod_id
                INNER JOIN dependencies d ON d.dependent_id = v.id
                WHERE d.dependency_file_name IS NOT NULL
                GROUP BY v.mod_id
            ),
            page_projects AS (
                SELECT
                    m.id,
                    m.slug,
                    m.name,
                    m.summary,
                    m.icon_url,
                    m.visibility,
                    m.in_review,
                    m.review_outcome,
                    m.queued,
                    m.initial_queued,
                    m.published,
                    m.updated,
                    m.organization_id,
                    o.name AS organization_name,
                    o.icon_url AS organization_icon_url,
                    owner.user_id AS owner_id,
                    owner.username AS owner_name,
                    owner.avatar_url AS owner_icon_url,
                    CASE
                        WHEN jsonb_typeof(m.components -> 'minecraft_server') = 'object'
                            THEN ARRAY_APPEND(
                                ARRAY_REMOVE(
                                    COALESCE(ppt.project_types::text[], ARRAY[]::text[]),
                                    'modpack'
                                ),
                                'minecraft_java_server'
                            )
                        ELSE COALESCE(ppt.project_types::text[], ARRAY[]::text[])
                    END AS project_types,
                    COALESCE(ped.external_dependencies_count, 0) AS external_dependencies_count
                FROM page_ids page
                INNER JOIN mods m ON m.id = page.id
                LEFT JOIN organizations o ON o.id = m.organization_id
                LEFT JOIN LATERAL (
                    SELECT
                        tm.user_id,
                        u.username,
                        u.avatar_url
                    FROM team_members tm
                    INNER JOIN users u ON u.id = tm.user_id
                    WHERE tm.team_id = m.team_id
                        AND tm.is_owner
                    ORDER BY tm.ordering ASC
                    LIMIT 1
                ) owner ON m.organization_id IS NULL
                LEFT JOIN page_project_types ppt ON ppt.mod_id = m.id
                LEFT JOIN page_external_dependencies ped ON ped.mod_id = m.id
            )
            SELECT
                total.total_count AS "total_count!",
                page_projects.id AS "id?",
                page_projects.slug AS "slug?",
                page_projects.name AS "name?",
                page_projects.summary AS "summary?",
                page_projects.icon_url AS "icon_url?",
                page_projects.visibility AS "visibility?",
                page_projects.in_review AS "in_review?",
                page_projects.review_outcome AS "review_outcome?",
                page_projects.queued AS "queued?",
                page_projects.initial_queued AS "initial_queued?",
                page_projects.published AS "published?",
                page_projects.updated AS "updated?",
                page_projects.organization_id AS "organization_id?",
                page_projects.organization_name AS "organization_name?",
                page_projects.organization_icon_url AS "organization_icon_url?",
                page_projects.owner_id AS "owner_id?",
                page_projects.owner_name AS "owner_name?",
                page_projects.owner_icon_url AS "owner_icon_url?",
                page_projects.project_types AS "project_types?: Vec<String>",
                page_projects.external_dependencies_count AS "external_dependencies_count?"
            FROM total
            LEFT JOIN page_projects ON true
            ORDER BY
                CASE WHEN $5 = 'newest' THEN COALESCE(page_projects.queued, page_projects.published) END DESC NULLS LAST,
                CASE WHEN $5 = 'oldest_initial' THEN COALESCE(page_projects.initial_queued, page_projects.published) END ASC NULLS LAST,
                CASE WHEN $5 = 'oldest' THEN COALESCE(page_projects.queued, page_projects.published) END ASC NULLS LAST,
                page_projects.id ASC
            "#,
            true,
            &listed_version_statuses,
            count,
            offset,
            sort,
            tech_review,
        )
        .fetch_all(&**pool)
        .await
        .internal_context("failed to fetch projects awaiting review")?;

        let total =
            project_rows.first().map(|row| row.total_count).unwrap_or(0);
        let mut projects = Vec::new();
        for row in project_rows {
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
            )
            .api_context("executing `row_to_queue_project`")?
            {
                projects.push(project);
            }
        }

        (total, projects)
    };

    Ok(web::Json(ModerationProjectsResponse { total, projects }))
}

#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    params(
		("has_external_dependencies" = Option<bool>, Query),
		("tech_review" = Option<TechReviewFilter>, Query),
		("query" = Option<String>, Query),
		("project_type" = Option<String>, Query),
		("sort" = Option<ModerationProjectsSort>, Query)
	),
    responses((status = OK, body = ModerationProjectIdsResponse))
)]
#[get("/projects/ids")]
pub async fn get_project_ids(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    request_opts: web::Query<ProjectsRequestOptions>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ModerationProjectIdsResponse>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let request_opts = request_opts.into_inner();
    let query = normalize_optional_string(request_opts.query.as_deref());
    let project_type =
        normalize_optional_string(request_opts.project_type.as_deref());
    let sort = request_opts.sort.unwrap_or_default().as_str();
    let listed_version_statuses = listed_version_statuses();
    let tech_review = request_opts.tech_review.in_tech_review();
    let needs_filtered_queue = query.is_some()
        || project_type.is_some()
        || request_opts.has_external_dependencies.is_some()
        || matches!(sort, "most_external_deps" | "least_external_deps");

    let ids = if needs_filtered_queue {
        let project_rows = sqlx::query!(
            r#"
            WITH moderation_projects AS (
                SELECT
                    m.id,
                    m.slug,
                    m.name,
                    m.summary,
                    m.description,
                    m.queued,
                    m.initial_queued,
                    m.published,
                    m.organization_id,
                    m.team_id,
                    m.components
                FROM mods m
                WHERE
                    m.in_review = $1
                    AND (
                        $7::bool IS NULL
                        OR EXISTS (
                            SELECT 1
                            FROM delphi_tech_review_queue trq
                            WHERE trq.project_id = m.id
                        ) = $7
                    )
            ),
            external_dependencies AS (
                SELECT
                    v.mod_id,
                    COUNT(*) AS external_dependencies_count
                FROM versions v
                INNER JOIN moderation_projects mp ON mp.id = v.mod_id
                INNER JOIN dependencies d ON d.dependent_id = v.id
                WHERE d.dependency_file_name IS NOT NULL
                GROUP BY v.mod_id
            ),
            version_project_types AS (
                SELECT
                    v.mod_id,
                    ARRAY_AGG(DISTINCT pt.name::text) FILTER (WHERE pt.name IS NOT NULL) AS project_types
                FROM versions v
                INNER JOIN moderation_projects mp ON mp.id = v.mod_id
                INNER JOIN loaders_versions lv ON v.id = lv.version_id
                INNER JOIN loaders l ON lv.loader_id = l.id
                INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = l.id
                INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                WHERE v.status = ANY($2)
                GROUP BY v.mod_id
            ),
            queue_projects AS (
                SELECT
                    mp.id,
                    mp.slug,
                    mp.name,
                    mp.summary,
                    mp.description,
                    mp.queued,
                    mp.initial_queued,
                    mp.published,
                    search_organization.name AS organization_name,
                    search_owner.username AS owner_name,
                    CASE
                        WHEN jsonb_typeof(mp.components -> 'minecraft_server') = 'object'
                            THEN ARRAY_APPEND(
                                ARRAY_REMOVE(
                                    COALESCE(vpt.project_types::text[], ARRAY[]::text[]),
                                    'modpack'
                                ),
                                'minecraft_java_server'
                            )
                        ELSE COALESCE(vpt.project_types::text[], ARRAY[]::text[])
                    END AS project_types,
                    COALESCE(ed.external_dependencies_count, 0) AS external_dependencies_count
                FROM moderation_projects mp
                LEFT JOIN organizations search_organization
                    ON search_organization.id = mp.organization_id
                    AND $3::text IS NOT NULL
                LEFT JOIN LATERAL (
                    SELECT
                        u.username
                    FROM team_members tm
                    INNER JOIN users u ON u.id = tm.user_id
                    WHERE tm.team_id = mp.team_id
                        AND tm.is_owner
                    ORDER BY tm.ordering ASC
                    LIMIT 1
                ) search_owner ON $3::text IS NOT NULL
                    AND mp.organization_id IS NULL
                LEFT JOIN external_dependencies ed ON ed.mod_id = mp.id
                LEFT JOIN version_project_types vpt ON vpt.mod_id = mp.id
            )
            SELECT id
            FROM queue_projects
            WHERE
                (
                    $3::text IS NULL
                    OR name ILIKE '%' || $3 || '%'
                    OR slug ILIKE '%' || $3 || '%'
                    OR summary ILIKE '%' || $3 || '%'
                    OR description ILIKE '%' || $3 || '%'
                    OR owner_name ILIKE '%' || $3 || '%'
                    OR organization_name ILIKE '%' || $3 || '%'
                    OR EXISTS (
                        SELECT 1
                        FROM UNNEST(project_types) AS searched_project_type(project_type)
                        WHERE searched_project_type.project_type ILIKE '%' || $3 || '%'
                    )
                )
                AND (
                    $4::text IS NULL
                    OR ($4 = 'none' AND CARDINALITY(project_types) = 0)
                    OR ($4 = 'minecraft_java_server' AND project_types @> ARRAY['minecraft_java_server']::text[])
                    OR ($4 <> 'none' AND $4 <> 'minecraft_java_server' AND project_types[1] = $4)
                )
                AND ($5::boolean IS NULL OR (external_dependencies_count > 0) = $5)
            ORDER BY
                CASE WHEN $6 = 'most_external_deps' THEN external_dependencies_count END DESC,
                CASE WHEN $6 = 'least_external_deps' THEN external_dependencies_count END ASC,
                CASE WHEN $6 = 'newest' THEN COALESCE(queued, published) END DESC NULLS LAST,
                CASE WHEN $6 = 'oldest_initial' THEN COALESCE(initial_queued, published) END ASC NULLS LAST,
                CASE WHEN $6 IN ('oldest', 'most_external_deps', 'least_external_deps') THEN COALESCE(queued, published) END ASC NULLS LAST,
                id ASC
            "#,
            true,
            &listed_version_statuses,
            query,
            project_type,
            request_opts.has_external_dependencies,
            sort,
            tech_review,
        )
        .fetch_all(&**pool)
        .await
        .internal_context("failed to fetch filtered project ids awaiting review")?;

        project_rows
            .into_iter()
            .map(|row| ProjectId::from(database::models::DBProjectId(row.id)))
            .collect()
    } else {
        let project_rows = sqlx::query!(
            r#"
            SELECT id
            FROM mods
            WHERE
                in_review = $1
                AND (
                    $3::bool IS NULL
                    OR EXISTS (
                        SELECT 1
                        FROM delphi_tech_review_queue trq
                        WHERE trq.project_id = mods.id
                    ) = $3
                )
            ORDER BY
                CASE WHEN $2 = 'newest' THEN COALESCE(queued, published) END DESC NULLS LAST,
                CASE WHEN $2 = 'oldest_initial' THEN COALESCE(initial_queued, published) END ASC NULLS LAST,
                CASE WHEN $2 = 'oldest' THEN COALESCE(queued, published) END ASC NULLS LAST,
                id ASC
            "#,
            true,
            sort,
            tech_review,
        )
        .fetch_all(&**pool)
        .await
        .internal_context("failed to fetch project ids awaiting review")?;

        project_rows
            .into_iter()
            .map(|row| ProjectId::from(database::models::DBProjectId(row.id)))
            .collect()
    };

    Ok(web::Json(ModerationProjectIdsResponse { ids }))
}

fn row_to_queue_project(
    id: Option<i64>,
    slug: Option<String>,
    name: Option<String>,
    summary: Option<String>,
    icon_url: Option<String>,
    visibility: Option<String>,
    in_review: Option<bool>,
    review_outcome: Option<String>,
    queued: Option<DateTime<Utc>>,
    initial_queued: Option<DateTime<Utc>>,
    published: Option<DateTime<Utc>>,
    updated: Option<DateTime<Utc>>,
    organization_id: Option<i64>,
    organization_name: Option<String>,
    organization_icon_url: Option<String>,
    owner_id: Option<i64>,
    owner_name: Option<String>,
    owner_icon_url: Option<String>,
    project_types: Option<Vec<String>>,
    external_dependencies_count: Option<i64>,
) -> Result<Option<ModerationQueueProject>, ApiError> {
    let Some(id) = id else {
        return Ok(None);
    };

    let project_id = ProjectId::from(database::models::DBProjectId(id));
    let name = name.internal_context_with(|| {
        anyhow!(
            "project {project_id} is missing `name` in moderation queue row"
        )
    })?;
    let summary = summary.internal_context_with(|| {
        anyhow!(
            "project {project_id} is missing `summary` in moderation queue row"
        )
    })?;
    let visibility = visibility.internal_context_with(|| {
        anyhow!("project {project_id} is missing `visibility` in moderation queue row")
    })?;
    let in_review = in_review.internal_context_with(|| {
        anyhow!("project {project_id} is missing `in_review` in moderation queue row")
    })?;
    let review_outcome = review_outcome.internal_context_with(|| {
        anyhow!("project {project_id} is missing `review_outcome` in moderation queue row")
    })?;
    let visibility = ProjectVisibility::from_string(&visibility);
    let review_outcome = ReviewOutcome::from_string(&review_outcome);
    let effective_visibility =
        DBProject::calculate_effective_visibility(visibility, review_outcome);
    let published = published.internal_context_with(|| {
        anyhow!(
            "project {project_id} is missing `published` in moderation queue row"
        )
    })?;
    let updated = updated.internal_context_with(|| {
        anyhow!(
            "project {project_id} is missing `updated` in moderation queue row"
        )
    })?;
    let ownership = row_to_ownership(
        project_id,
        organization_id,
        organization_name,
        organization_icon_url,
        owner_id,
        owner_name,
        owner_icon_url,
    )
    .api_context("executing `row_to_ownership`")?;

    Ok(Some(ModerationQueueProject {
        id: project_id,
        slug,
        name,
        summary,
        icon_url,
        visibility,
        in_review,
        review_outcome,
        effective_visibility,
        queued,
        initial_queued,
        published,
        updated,
        project_types: project_types.unwrap_or_default(),
        ownership,
        external_dependencies_count: external_dependencies_count.unwrap_or(0),
    }))
}

/// Splits a project filter into the IDs it could name and the lowercased slugs, as
/// project lookups do, since each entry may be either.
fn project_filter(projects: &[String]) -> (Vec<i64>, Vec<String>) {
    let projects = projects
        .iter()
        .map(|project| project.trim())
        .filter(|project| !project.is_empty());
    let ids = projects
        .clone()
        .filter_map(|project| parse_base62(project).ok())
        .map(|id| id as i64)
        .collect();
    let slugs = projects.map(str::to_lowercase).collect();
    (ids, slugs)
}

fn normalize_optional_string(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn listed_version_statuses() -> Vec<String> {
    VersionStatus::iterator()
        .filter(|status| status.is_listed())
        .map(|status| status.as_str().to_string())
        .collect()
}

fn row_to_ownership(
    project_id: ProjectId,
    organization_id: Option<i64>,
    organization_name: Option<String>,
    organization_icon_url: Option<String>,
    owner_id: Option<i64>,
    owner_name: Option<String>,
    owner_icon_url: Option<String>,
) -> Result<Ownership, ApiError> {
    if let Some(organization_id) = organization_id {
        let organization_name =
            organization_name.internal_context_with(|| {
                anyhow!(
                    "project {project_id} is owned by organization {} without a valid name",
                    OrganizationId::from(database::models::DBOrganizationId(
                        organization_id
                    ))
                )
            })?;

        return Ok(Ownership::Organization {
            id: OrganizationId::from(database::models::DBOrganizationId(
                organization_id,
            )),
            name: organization_name,
            icon_url: organization_icon_url,
        });
    }

    let owner_id = owner_id.internal_context_with(|| {
        anyhow!("project {project_id} is owned by a team without a valid owner")
    })?;
    let owner_name = owner_name.internal_context_with(|| {
        anyhow!(
            "project {project_id} is owned by a team owner without a valid name"
        )
    })?;

    Ok(Ownership::User {
        id: UserId::from(database::models::DBUserId(owner_id)),
        name: owner_name,
        icon_url: owner_icon_url,
    })
}

/// Get project moderation metadata.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
	responses((status = OK, body = MissingMetadata))
)]
#[get("/project/{id}")]
pub async fn get_project_meta(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    info: web::Path<(String,)>,
) -> Result<web::Json<MissingMetadata>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let project_id = info.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?;

    if let Some(project) = project {
        let rows = sqlx::query!(
            "
            SELECT
            f.metadata, v.id version_id
            FROM versions v
            INNER JOIN files f ON f.version_id = v.id
            WHERE v.mod_id = $1
            ",
            project.inner.id.0
        )
        .fetch_all(&**pool)
        .await
        .internal_context("querying database for `get_project_meta`")?;

        let mut merged = MissingMetadata {
            identified: HashMap::new(),
            flame_files: HashMap::new(),
            unknown_files: HashMap::new(),
        };

        let mut check_hashes = Vec::new();
        let mut check_flames = Vec::new();

        for row in rows {
            if let Some(metadata) = row
                .metadata
                .and_then(|x| serde_json::from_value::<MissingMetadata>(x).ok())
            {
                merged.identified.extend(metadata.identified);
                merged.flame_files.extend(metadata.flame_files);
                merged.unknown_files.extend(metadata.unknown_files);

                check_hashes.extend(merged.flame_files.keys().cloned());
                check_hashes.extend(merged.unknown_files.keys().cloned());
                check_flames
                    .extend(merged.flame_files.values().map(|x| x.id as i32));
            }
        }

        let rows = sqlx::query!(
            "
            SELECT encode(mef.sha1, 'escape') sha1, mel.status status
            FROM moderation_external_files mef
            INNER JOIN moderation_external_licenses mel ON mef.external_license_id = mel.id
            WHERE mef.sha1 = ANY($1)
            ",
            &check_hashes
                .iter()
                .map(|x| x.as_bytes().to_vec())
                .collect::<Vec<_>>()
        )
        .fetch_all(&**pool)
        .await.internal_context("querying database for `get_project_meta`")?;

        for row in rows {
            if let Some(sha1) = row.sha1 {
                if let Some(val) = merged.flame_files.remove(&sha1) {
                    merged.identified.insert(
                        sha1,
                        IdentifiedFile {
                            file_name: val.file_name,
                            status: ApprovalType::from_string(&row.status)
                                .unwrap_or(ApprovalType::Unidentified),
                        },
                    );
                } else if let Some(val) = merged.unknown_files.remove(&sha1) {
                    merged.identified.insert(
                        sha1,
                        IdentifiedFile {
                            file_name: val,
                            status: ApprovalType::from_string(&row.status)
                                .unwrap_or(ApprovalType::Unidentified),
                        },
                    );
                }
            }
        }

        let rows = sqlx::query!(
            "
            SELECT mel.id, mel.flame_project_id, mel.status status
            FROM moderation_external_licenses mel
            WHERE mel.flame_project_id = ANY($1)
            ",
            &check_flames,
        )
        .fetch_all(&**pool)
        .await
        .internal_context("querying database for `get_project_meta`")?;

        for row in rows {
            if let Some(sha1) = merged
                .flame_files
                .iter()
                .find(|x| Some(x.1.id as i32) == row.flame_project_id)
                .map(|x| x.0.clone())
                && let Some(val) = merged.flame_files.remove(&sha1)
            {
                merged.identified.insert(
                    sha1,
                    IdentifiedFile {
                        file_name: val.file_name.clone(),
                        status: ApprovalType::from_string(&row.status)
                            .unwrap_or(ApprovalType::Unidentified),
                    },
                );
            }
        }

        Ok(web::Json(merged))
    } else {
        Err(ApiError::NotFound(anyhow!("resource not found")))
    }
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Judgement {
    Flame {
        id: i32,
        status: ApprovalType,
        link: String,
        title: String,
    },
    Unknown {
        status: ApprovalType,
        proof: Option<String>,
        link: Option<String>,
        title: Option<String>,
    },
}

/// Update project moderation judgements.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
	responses((status = NO_CONTENT))
)]
#[post("/project")]
pub async fn set_project_meta(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    judgements: web::Json<HashMap<String, Judgement>>,
) -> Result<(), ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let mut licenses = Vec::new();
    let mut file_hashes = Vec::new();
    let mut file_filenames = Vec::new();
    let mut file_license_ids = Vec::new();

    for (hash, judgement) in judgements.0 {
        let id = random_base62(8);

        let (title, status, link, proof, flame_id) = match judgement {
            Judgement::Flame {
                id,
                status,
                link,
                title,
            } => (
                Some(title),
                status,
                Some(link),
                Some("See Flame page/license for permission".to_string()),
                Some(id),
            ),
            Judgement::Unknown {
                status,
                proof,
                link,
                title,
            } => (title, status, link, proof, None),
        };

        licenses.push(moderation_external_item::ExternalLicense {
            id: id as i64,
            title,
            status: status.as_str().to_string(),
            link,
            proof,
            flame_project_id: flame_id,
        });
        file_hashes.push(hash);
        file_filenames.push(None);
        file_license_ids.push(id as i64);
    }

    let user_id = database::models::ids::DBUserId::from(user.id);

    moderation_external_item::ExternalLicense::insert_many(
        &mut transaction,
        &licenses,
        user_id,
    )
    .await
    .internal_context("inserting database records for `set_project_meta`")?;

    moderation_external_item::ExternalLicense::insert_files(
        &mut transaction,
        &file_hashes
            .iter()
            .map(|x| x.as_bytes().to_vec())
            .collect::<Vec<_>>(),
        &file_filenames,
        &file_license_ids,
        user_id,
    )
    .await
    .internal_context("inserting database records for `set_project_meta`")?;

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(())
}

/// Acquire a moderation lock.
/// Returns success if acquired, or info about who holds the lock if blocked.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    responses(
        (status = OK, body = LockAcquireResponse),
        (status = NOT_FOUND, description = "Project not found")
    )
)]
#[post("/lock/{project_id}")]
pub async fn acquire_lock(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(String,)>,
) -> Result<web::Json<LockAcquireResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let project_id_str = path.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id_str, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?
            .not_found_context("resource not found")?;

    let db_project_id = project.inner.id;
    let db_user_id = database::models::DBUserId::from(user.id);

    match DBModerationLock::acquire(db_project_id, db_user_id, &pool)
        .await
        .internal_context("executing `DBModerationLock::acquire`")?
    {
        Ok(()) => Ok(web::Json(LockAcquireResponse {
            success: true,
            is_own_lock: true,
            locked_by: None,
            locked_at: None,
            expires_at: None,
            expired: None,
        })),
        Err(lock) => Ok(web::Json(LockAcquireResponse {
            success: false,
            is_own_lock: false,
            locked_by: Some(LockedByUser {
                id: UserId::from(lock.moderator_id).to_string(),
                username: lock.moderator_username,
                avatar_url: lock.moderator_avatar_url,
            }),
            locked_at: Some(lock.locked_at),
            expires_at: Some(lock.expires_at),
            expired: Some(lock.expired),
        })),
    }
}

/// Override a moderation lock.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    responses(
        (status = OK, body = LockAcquireResponse),
        (status = NOT_FOUND, description = "Project not found")
    )
)]
#[post("/lock/{project_id}/override")]
pub async fn override_lock(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(String,)>,
) -> Result<web::Json<LockAcquireResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let project_id_str = path.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id_str, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?
            .not_found_context("resource not found")?;

    let db_project_id = project.inner.id;
    let db_user_id = database::models::DBUserId::from(user.id);

    DBModerationLock::force_acquire(db_project_id, db_user_id, &pool)
        .await
        .internal_context("executing `DBModerationLock::force_acquire`")?;

    Ok(web::Json(LockAcquireResponse {
        success: true,
        is_own_lock: true,
        locked_by: None,
        locked_at: None,
        expires_at: None,
        expired: None,
    }))
}

/// List all existing moderation lock records keyed by canonical project ID.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    responses((status = OK, body = HashMap<String, LockStatusResponse>))
)]
#[get("/locks")]
pub async fn get_lock_statuses(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<HashMap<String, LockStatusResponse>>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?
    .user;
    let locks = DBModerationLock::get_all_with_user(&ro_pool)
        .await
        .internal_context("fetching moderation locks from database")?;
    let user_id = DBUserId::from(user.id);
    Ok(web::Json(
        locks
            .into_iter()
            .map(|lock| {
                (
                    ProjectId::from(lock.project_id).to_string(),
                    lock_status_response(Some(lock), user_id),
                )
            })
            .collect(),
    ))
}

fn lock_status_response(
    lock: Option<ModerationLockWithUser>,
    user_id: DBUserId,
) -> LockStatusResponse {
    match lock {
        Some(lock) => LockStatusResponse {
            locked: true,
            is_own_lock: lock.moderator_id == user_id,
            locked_by: Some(LockedByUser {
                id: UserId::from(lock.moderator_id).to_string(),
                username: lock.moderator_username,
                avatar_url: lock.moderator_avatar_url,
            }),
            locked_at: Some(lock.locked_at),
            expires_at: Some(lock.expires_at),
            expired: Some(lock.expired),
        },
        None => LockStatusResponse {
            locked: false,
            is_own_lock: false,
            locked_by: None,
            locked_at: None,
            expires_at: None,
            expired: None,
        },
    }
}

/// Get moderation lock status.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    responses(
        (status = OK, body = LockStatusResponse),
        (status = NOT_FOUND, description = "Project not found")
    )
)]
#[get("/lock/{project_id}")]
pub async fn get_lock_status(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(String,)>,
) -> Result<web::Json<LockStatusResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let project_id_str = path.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id_str, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?
            .not_found_context("resource not found")?;

    let db_project_id = project.inner.id;
    let db_user_id = database::models::DBUserId::from(user.id);

    let lock = DBModerationLock::get_with_user(db_project_id, &pool)
        .await
        .internal_context("fetching moderation lock from database")?;
    Ok(web::Json(lock_status_response(lock, db_user_id)))
}

/// Release a moderation lock.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    responses(
        (status = OK, body = LockReleaseResponse),
        (status = NOT_FOUND, description = "Project not found")
    )
)]
#[delete("/lock/{project_id}")]
pub async fn release_lock(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(String,)>,
) -> Result<web::Json<LockReleaseResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let project_id_str = path.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id_str, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?
            .not_found_context("resource not found")?;

    let db_project_id = project.inner.id;
    let db_user_id = database::models::DBUserId::from(user.id);

    let released = DBModerationLock::release(db_project_id, db_user_id, &pool)
        .await
        .internal_context("executing `DBModerationLock::release`")?;

    let _ = DBModerationLock::cleanup_expired(&pool).await;

    Ok(web::Json(LockReleaseResponse { success: released }))
}

/// Release a moderation lock by beacon.
///
/// For use with `navigator.sendBeacon`, which cannot set `Authorization` or send `DELETE`.
/// The body must be `text/plain` containing the same token value as the `Authorization` header
/// (optional `Bearer ` prefix). This avoids a CORS preflight compared to `application/json`.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    request_body(
        content = String,
        description = "Token value (same as Authorization header)",
        content_type = "text/plain"
    ),
    responses(
        (status = OK, body = LockReleaseResponse),
        (status = NOT_FOUND, description = "Project not found")
    )
)]
#[post("/lock/{project_id}/release")]
pub async fn release_lock_beacon(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(String,)>,
    body: String,
) -> Result<web::Json<LockReleaseResponse>, ApiError> {
    let token = body.trim();
    if token.is_empty() {
        return Err(ApiError::Request(anyhow!(
            "missing token in request body",
        )));
    }
    let token = token.strip_prefix("Bearer ").unwrap_or(token).trim();

    let user = get_user_from_bearer_token(
        &req,
        Some(token),
        &**pool,
        &redis,
        &session_queue,
        false,
    )
    .await
    .auth_context("authenticating API request")?;

    if !user.scopes.contains(Scopes::MODERATION_WRITE) {
        return Err(ApiError::Auth(anyhow!(
            "only moderators may release moderation locks",
        )));
    }
    let user = user.user;

    let project_id_str = path.into_inner().0;
    let project =
        database::models::DBProject::get(&project_id_str, &**pool, &redis)
            .await
            .internal_context("fetching project from database")?
            .not_found_context("resource not found")?;

    let db_project_id = project.inner.id;
    let db_user_id = database::models::DBUserId::from(user.id);

    let released = DBModerationLock::release(db_project_id, db_user_id, &pool)
        .await
        .internal_context("executing `DBModerationLock::release`")?;

    let _ = DBModerationLock::cleanup_expired(&pool).await;

    Ok(web::Json(LockReleaseResponse { success: released }))
}

/// Delete all moderation locks.
#[utoipa::path(
	context_path = "/moderation",
	tag = "moderation",
    responses(
        (status = OK, body = DeleteAllLocksResponse),
        (status = UNAUTHORIZED, description = "Not an admin")
    )
)]
#[delete("/locks")]
pub async fn delete_all_locks(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<DeleteAllLocksResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::PROJECT_WRITE,
    )
    .await
    .auth_context("authenticating API request")?;

    if !user.scopes.contains(Scopes::ADMIN_WRITE) {
        return Err(ApiError::Auth(anyhow!(
            "You must be an admin to delete all locks",
        )));
    }

    let deleted_count = DBModerationLock::delete_all(&pool)
        .await
        .internal_context("deleting moderation locks from database")?;

    Ok(web::Json(DeleteAllLocksResponse { deleted_count }))
}

/// Get project id's for a given user with them grouped by their `ReviewOutcome`.
///
/// Only review outcomes with at least one project are present in the map.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = HashMap<ReviewOutcome, Vec<ProjectId>>))
)]
#[get("/user/{user_id}/all-projects-by-status")]
pub async fn get_user_project_by_status(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<HashMap<ReviewOutcome, Vec<ProjectId>>>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let target_user =
        database::models::DBUser::get(&info.into_inner().0, &**pool, &redis)
            .await
            .internal_context("fetching user from database")?
            .not_found_context("resource not found")?;

    let counts =
        user_projects_by_status(target_user.id, &**pool, &redis).await?;

    Ok(web::Json(counts))
}

/// Get project id's for a list of user's with them grouped by their `ReviewOutcome`.
///
/// Users that don't exist are silently omitted from the response; users
/// that exist but have no projects are included with an empty map.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("ids" = String, Query)),
    responses((status = OK, body = HashMap<UserId, HashMap<ReviewOutcome, Vec<ProjectId>>>))
)]
#[get("/users/all-projects-by-status")]
pub async fn get_users_project_by_status(
    req: HttpRequest,
    ids: web::Query<UserIds>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<
    web::Json<HashMap<UserId, HashMap<ReviewOutcome, Vec<ProjectId>>>>,
    ApiError,
> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let user_ids = serde_json::from_str::<Vec<String>>(&ids.ids)
        .request_context("deserializing JSON data")?;

    if user_ids.is_empty() {
        return Ok(web::Json(HashMap::new()));
    }

    let target_users =
        database::models::DBUser::get_many(&user_ids, &**pool, &redis)
            .await
            .internal_context("fetching users from database")?;

    let pool_ref = &**pool;
    let redis_ref = &*redis;

    let grouped_projects_by_user =
        try_join_all(target_users.into_iter().map(|target_user| async move {
            let counts =
                user_projects_by_status(target_user.id, pool_ref, redis_ref)
                    .await?;

            Ok::<_, ApiError>((UserId::from(target_user.id), counts))
        }))
        .await?
        .into_iter()
        .collect::<HashMap<_, _>>();

    Ok(web::Json(grouped_projects_by_user))
}

/// Get project id's for a given organization with them grouped by their `ReviewOutcome`.
///
/// Only review outcomes with at least one project are present in the map.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = HashMap<ReviewOutcome, Vec<ProjectId>>))
)]
#[get("/organization/{organization_id}/all-projects-by-status")]
pub async fn get_organization_project_by_status(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<HashMap<ReviewOutcome, Vec<ProjectId>>>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let target_org = database::models::DBOrganization::get(
        &info.into_inner().0,
        &**pool,
        &redis,
    )
    .await
    .internal_context("fetching organization from database")?
    .not_found_context("resource not found")?;

    let grouped_projects =
        organization_projects_by_status(target_org.id, &**pool, &redis).await?;

    Ok(web::Json(grouped_projects))
}

/// Get project id's for a list of organization's with them grouped by their `ReviewOutcome`.
///
/// Organizations that don't exist are silently omitted from the
/// response; organizations that exist but have no projects are included
/// with an empty map.
#[utoipa::path(
    context_path = "/moderation",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("ids" = String, Query)),
    responses((status = OK, body = HashMap<OrganizationId, HashMap<ReviewOutcome, Vec<ProjectId>>>))
)]
#[get("/organizations/all-projects-by-status")]
pub async fn get_organizations_project_by_status(
    req: HttpRequest,
    ids: web::Query<OrganizationIds>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<
    web::Json<HashMap<OrganizationId, HashMap<ReviewOutcome, Vec<ProjectId>>>>,
    ApiError,
> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let organization_ids = serde_json::from_str::<Vec<String>>(&ids.ids)
        .request_context("deserializing JSON data")?;

    if organization_ids.is_empty() {
        return Ok(web::Json(HashMap::new()));
    }

    let target_orgs = database::models::DBOrganization::get_many(
        &organization_ids,
        &**pool,
        &redis,
    )
    .await
    .internal_context("fetching organizations from database")?;

    let pool_ref = &**pool;
    let redis_ref = &*redis;

    let grouped_projects_by_org =
        try_join_all(target_orgs.into_iter().map(|target_org| async move {
            let counts = organization_projects_by_status(
                target_org.id,
                pool_ref,
                redis_ref,
            )
            .await?;

            Ok::<_, ApiError>((OrganizationId::from(target_org.id), counts))
        }))
        .await?
        .into_iter()
        .collect::<HashMap<_, _>>();

    Ok(web::Json(grouped_projects_by_org))
}

/// Groups the given User projects by their `ReviewOutcome`.
async fn user_projects_by_status<'a, E>(
    user_id: database::models::DBUserId,
    pool: E,
    redis: &RedisPool,
) -> Result<HashMap<ReviewOutcome, Vec<ProjectId>>, ApiError>
where
    E: database::Executor<'a, Database = sqlx::Postgres>
        + database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    let project_ids =
        database::models::DBUser::get_projects(user_id, pool, redis)
            .await
            .internal_context("fetching user's projects from database")?;

    group_projects_by_status(&project_ids, pool, redis).await
}

/// Groups the given Organization projects by their `ReviewOutcome`.
async fn organization_projects_by_status<'a, E>(
    organization_id: DBOrganizationId,
    pool: E,
    redis: &RedisPool,
) -> Result<HashMap<ReviewOutcome, Vec<ProjectId>>, ApiError>
where
    E: database::Executor<'a, Database = sqlx::Postgres>
        + database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    let project_ids = DBOrganization::get_projects(organization_id, pool)
        .await
        .internal_context("fetching project IDs from database")?;

    group_projects_by_status(&project_ids, pool, redis).await
}

/// Groups the given input Projects by their `ReviewOutcome`.
async fn group_projects_by_status<'a, E>(
    project_ids: &[DBProjectId],
    pool: E,
    redis: &RedisPool,
) -> Result<HashMap<ReviewOutcome, Vec<ProjectId>>, ApiError>
where
    E: database::Executor<'a, Database = sqlx::Postgres>
        + database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    if project_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let projects = DBProject::get_many_ids(project_ids, pool, redis)
        .await
        .internal_context("fetching projects from database")?;

    let mut grouped_projects: HashMap<ReviewOutcome, Vec<ProjectId>> =
        HashMap::new();
    for project in &projects {
        grouped_projects
            .entry(project.inner.review_outcome)
            .or_default()
            .push(project.inner.id.into());
    }

    Ok(grouped_projects)
}
