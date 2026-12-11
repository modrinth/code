use crate::routes::v3::projects::mutation::ProjectMutations;
use crate::util::error::ApiContext as _;
use std::{collections::HashMap, fmt};
use xredis::RedisPool;

use crate::database::PgPool;
use actix_web::{HttpRequest, get, patch, post, web};
use chrono::{DateTime, Utc};
use itertools::Itertools;
use serde::{Deserialize, Serialize};

use super::ownership::get_projects_ownership;
use crate::database::models::{DBOrganization, DBOrganizationId};
use crate::models::ids::OrganizationId;
use crate::models::projects::AutoApprovalCause;
use crate::routes::v3::organizations::OrganizationIds;
use crate::routes::v3::users::UserIds;
use crate::{
    auth::get_user_from_headers,
    database::{
        DBProject,
        models::{
            DBFileId, DBProjectId, DBThread, DBThreadId, DBUser, DBUserId,
            DBVersion, DBVersionId, DelphiReportId, DelphiReportIssueDetailsId,
            DelphiReportIssueId,
            delphi_report_item::{
                DelphiSeverity, DelphiStatus, DelphiVerdict, ReportIssueDetail,
            },
            thread_item::ThreadMessageBuilder,
            version_item::VersionQueryResult,
        },
    },
    models::{
        ids::{FileId, ProjectId, ThreadId, ThreadMessageId, VersionId},
        pats::Scopes,
        projects::{
            LegacyProjectStatus, Project, ProjectDelta, ProjectVisibility,
            ReviewOutcome,
        },
        threads::{MessageBody, Thread},
    },
    queue::session::AuthQueue,
    routes::{
        ApiError,
        internal::{delphi::tech_review_queue, moderation::Ownership},
    },
    search::SearchState,
    util::error::Context,
};
use anyhow::anyhow;
use ariadne::ids::UserId;
use futures_util::future::try_join_all;

pub mod global;
pub mod rules;
pub mod rules_scan;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(search_projects)
        .configure(global::config)
        .configure(rules::config)
        .configure(rules_scan::config)
        .service(get_project_report)
        .service(get_report)
        .service(get_issue)
        .service(submit_report)
        .service(update_issue_details)
        .service(update_global_issue_details)
        .service(get_user_flagged_projects)
        .service(get_users_flagged_projects)
        .service(get_organization_flagged_projects)
        .service(get_organizations_flagged_projects);
}

/// Arguments for searching project technical reviews.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SearchProjects {
    #[serde(default = "default_limit")]
    #[schema(default = 20)]
    pub limit: u64,
    #[serde(default)]
    #[schema(default = 0)]
    pub page: u64,
    #[serde(default)]
    pub filter: SearchProjectsFilter,
    #[serde(default = "default_sort_by")]
    pub sort_by: SearchProjectsSort,
}

fn default_limit() -> u64 {
    20
}

fn default_sort_by() -> SearchProjectsSort {
    SearchProjectsSort::CreatedAsc
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SearchProjectsFilter {
    #[serde(default)]
    pub project_type: Vec<String>,
    #[serde(default)]
    pub replied_to: Option<RepliedTo>,
    #[serde(default)]
    pub review_outcome: Vec<ReviewOutcome>,
    #[serde(default)]
    pub issue_type: Vec<String>,
}

/// Filter by whether a moderator has replied to the last message in the
/// project's moderation thread.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RepliedTo {
    /// Last message in the thread is from a moderator, indicating a moderator
    /// has replied to it.
    Replied,
    /// Last message in the thread is not from a moderator.
    Unreplied,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SearchProjectsSort {
    CreatedAsc,
    CreatedDesc,
    SeverityAsc,
    SeverityDesc,
}

impl fmt::Display for SearchProjectsSort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = serde_json::to_value(*self).unwrap();
        let s = s.as_str().unwrap();
        write!(f, "{s}")
    }
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FileReport {
    /// ID of this report.
    pub report_id: DelphiReportId,
    /// ID of the file that was scanned.
    pub file_id: FileId,
    /// When the report for this file was created.
    pub created: DateTime<Utc>,
    /// Why this project was flagged.
    pub flag_reason: FlagReason,
    /// According to this report, how likely is the project malicious?
    pub severity: DelphiSeverity,
    /// Name of the flagged file.
    pub file_name: String,
    /// Size of the flagged file, in bytes.
    pub file_size: i32,
    /// URL to download the flagged file.
    pub download_url: String,
    /// What issues appeared in the file.
    #[serde(default)]
    pub issues: Vec<FileIssue>,
}

/// Issue raised by Delphi in a flagged file.
///
/// The issue is scoped to the JAR, not any specific class, but issues can be
/// raised because they appeared in a class - see [`FileIssueDetails`].
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FileIssue {
    /// ID of the issue.
    pub id: DelphiReportIssueId,
    /// ID of the report this issue is a part of.
    pub report_id: DelphiReportId,
    /// Delphi-determined kind of issue that this is, e.g. `OBFUSCATED_NAMES`.
    ///
    /// Labrinth does not know the full set of kinds of issues, so this is kept
    /// as a string.
    pub issue_type: String,
    /// Details of why this issue might have been raised, such as what file it
    /// was found in.
    #[serde(default)]
    pub details: Vec<ReportIssueDetail>,
}

/// Why a project was flagged for technical review.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FlagReason {
    /// Delphi anti-malware scanner flagged a file in the project.
    Delphi,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct GetIssue {
    #[serde(default)]
    pub include_hidden: bool,
}

/// Get a Delphi report issue.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    params(GetIssue),
    responses((status = OK, body = inline(FileIssue)))
)]
#[get("/issue/{issue_id}")]
pub async fn get_issue(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(DelphiReportIssueId,)>,
    query: web::Query<GetIssue>,
) -> Result<web::Json<FileIssue>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let (issue_id,) = path.into_inner();
    let row = sqlx::query!(
        r#"
        SELECT
            to_jsonb(dri)
            || jsonb_build_object(
                -- TODO: replace with `json_array` in Postgres 16
                'details', (
                    SELECT coalesce(jsonb_agg(
                        jsonb_build_object(
                            'id', didws.id,
                            'issue_id', didws.issue_id,
                            'key', didws.key,
                            'file_path', didws.file_path,
                            'decompiled_source', didws.decompiled_source,
                            'data', didws.data,
                            'severity', didws.severity,
                            'local_status', didws.local_status,
                            'global_status', didws.global_status,
                            'status', didws.status
                        )
                    ), '[]'::jsonb)
                    FROM delphi_issue_details_with_statuses didws
                    WHERE
                        didws.issue_id = dri.id
                        AND ($2 OR didws.severity != 'hidden')
                )
            ) AS "data!: sqlx::types::Json<FileIssue>"
        FROM delphi_report_issues dri
        WHERE dri.id = $1
        "#,
        issue_id as DelphiReportIssueId,
        query.include_hidden,
    )
    .fetch_optional(&**pool)
    .await
    .internal_context("failed to fetch issue from database")?
    .not_found_context("resource not found")?;

    Ok(web::Json(row.data.0))
}

/// Get a project technical report.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = inline(FileReport)))
)]
#[get("/report/{id}")]
pub async fn get_report(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(DelphiReportId,)>,
) -> Result<web::Json<FileReport>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let (report_id,) = path.into_inner();

    let row = sqlx::query!(
        r#"
        SELECT DISTINCT ON (dr.id)
            to_jsonb(dr)
            || jsonb_build_object(
                'report_id', dr.id,
                'file_id', to_base62(f.id),
                'version_id', to_base62(v.id),
                'project_id', to_base62(v.mod_id),
                'file_name', f.filename,
                'file_size', f.size,
                'flag_reason', 'delphi',
                'download_url', f.url,
                'severity', COALESCE((
                    SELECT MAX(didws.severity)
                    FROM delphi_report_issues severity_issue
                    INNER JOIN delphi_issue_details_with_statuses didws
                        ON didws.issue_id = severity_issue.id
                    WHERE
                        severity_issue.report_id = dr.id
                        AND didws.severity != 'hidden'
                ), 'low'::delphi_severity),
                -- TODO: replace with `json_array` in Postgres 16
				'issues', (
					SELECT coalesce(json_agg(
						to_jsonb(dri)
						|| jsonb_build_object(
							-- TODO: replace with `json_array` in Postgres 16
							'details', (
								SELECT coalesce(jsonb_agg(
                                    jsonb_build_object(
                                        'id', didws.id,
                                        'issue_id', didws.issue_id,
                                        'key', didws.key,
                                        'file_path', didws.file_path,
                                        'decompiled_source', didws.decompiled_source,
                                        'data', didws.data,
                                        'severity', didws.severity,
                                        'local_status', didws.local_status,
                                        'global_status', didws.global_status,
                                        'status', didws.status
                                    )
                                ), '[]'::jsonb)
                                FROM delphi_issue_details_with_statuses didws
                                WHERE
                                    didws.issue_id = dri.id
                                    AND didws.severity != 'hidden'
                            )
						)
					), '[]'::json)
					FROM delphi_report_issues dri
					WHERE
                        dri.report_id = dr.id
                        AND EXISTS (
                            SELECT 1
                            FROM delphi_issue_details_with_statuses visible_detail
                            WHERE
                                visible_detail.issue_id = dri.id
                                AND visible_detail.severity != 'hidden'
                        )
                )
            ) AS "data!: sqlx::types::Json<FileReport>"
        FROM delphi_reports dr
        INNER JOIN files f ON f.id = dr.file_id
        INNER JOIN versions v ON v.id = f.version_id
        WHERE dr.id = $1
        "#,
        report_id as DelphiReportId,
    )
    .fetch_optional(&**pool)
    .await
    .internal_context("failed to fetch report from database")?
    .not_found_context("resource not found")?;

    Ok(web::Json(row.data.0))
}

/// See [`search_projects`].
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SearchResponse {
    /// List of reported projects returned, and their report data.
    pub project_reports: Vec<ProjectReport>,
    /// Fetched project information for projects in the returned reports.
    pub projects: HashMap<ProjectId, ProjectModerationInfo>,
    /// Fetched moderation threads for projects in the returned reports.
    pub threads: HashMap<ThreadId, Thread>,
    /// Fetched owner information for projects.
    pub ownership: HashMap<ProjectId, Ownership>,
}

/// Response for a single project's technical review report.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectReportResponse {
    /// The project's technical review report.
    pub project_report: Option<ProjectReport>,
    /// Whether the project is currently in the technical review queue.
    pub in_tech_review: bool,
    /// The moderation thread for this project.
    pub thread: Thread,
}

/// Single project's reports from a search response.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectReport {
    /// ID of the project this report is for.
    pub project_id: ProjectId,
    /// Highest severity of any report of any file of any version under this
    /// project.
    pub max_severity: Option<DelphiSeverity>,
    /// Reports for this project's versions.
    #[serde(default)]
    pub versions: Vec<VersionReport>,
}

/// Single project version's reports from a search response.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct VersionReport {
    /// ID of the project version this report is for.
    pub version_id: VersionId,
    /// Version number of the project version this report is for.
    pub version_number: String,
    /// Reports for this version's files.
    #[serde(default)]
    pub files: Vec<FileReport>,
}

/// Limited set of project information returned by [`search_projects`].
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ProjectModerationInfo {
    /// Project ID.
    pub id: ProjectId,
    /// Project moderation thread ID.
    pub thread_id: ThreadId,
    /// Project name.
    pub name: String,
    /// Creator-selected visibility.
    pub visibility: ProjectVisibility,
    pub in_review: bool,
    pub review_outcome: ReviewOutcome,
    pub effective_visibility: ProjectVisibility,
    /// The aggregated project typos of the versions of this project
    #[serde(default)]
    pub project_types: Vec<String>,
    /// The URL of the icon of the project
    pub icon_url: Option<String>,
}

async fn fetch_project_reports(
    project_ids: &[DBProjectId],
    pool: &PgPool,
    redis: &RedisPool,
    include_hidden: bool,
) -> Result<Vec<ProjectReport>, ApiError> {
    struct FileRow {
        file_id: DBFileId,
        version_id: DBVersionId,
        url: String,
        filename: String,
        size: i32,
    }

    struct DelphiReportRow {
        report_id: DelphiReportId,
        file_id: DBFileId,
        created: DateTime<Utc>,
        severity: DelphiSeverity,
    }

    struct DelphiReportIssueRow {
        id: DelphiReportIssueId,
        report_id: DelphiReportId,
        issue_type: String,
    }

    let version_id_rows = sqlx::query!(
        "SELECT id FROM versions WHERE mod_id = ANY($1::bigint[]) ORDER BY id",
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>()
    )
    .fetch_all(pool)
    .await
    .internal_context("failed to fetch version ids")?;

    let version_ids: Vec<DBVersionId> = version_id_rows
        .into_iter()
        .map(|r| DBVersionId(r.id))
        .collect();

    let versions = DBVersion::get_many(&version_ids, pool, redis)
        .await
        .internal_context("failed to fetch versions")?;

    let file_rows = sqlx::query!(
        r#"
        SELECT
            id AS "file_id: DBFileId",
            version_id AS "version_id: DBVersionId",
            url,
            filename,
            size
        FROM files
        WHERE version_id = ANY($1::bigint[])
        ORDER BY version_id, id
        "#,
        &version_ids.iter().map(|id| id.0).collect::<Vec<_>>()
    )
    .fetch_all(pool)
    .await
    .internal_context("failed to fetch files")?;

    let report_rows = sqlx::query!(
        r#"
        SELECT DISTINCT ON (file_id)
            id AS "report_id!: DelphiReportId",
            file_id AS "file_id!: DBFileId",
            created,
            severity AS "severity!: DelphiSeverity"
        FROM delphi_reports
        WHERE
            file_id IS NOT NULL
            AND file_id = ANY($1::bigint[])
        ORDER BY file_id, delphi_version DESC
        "#,
        &file_rows.iter().map(|f| f.file_id.0).collect::<Vec<_>>()
    )
    .fetch_all(pool)
    .await
    .internal_context("failed to fetch delphi reports")?;

    let issue_rows = sqlx::query!(
        r#"
        SELECT
            id AS "id: DelphiReportIssueId",
            report_id AS "report_id: DelphiReportId",
            issue_type
        FROM delphi_report_issues
        WHERE report_id = ANY($1::bigint[])
        ORDER BY report_id, id
        "#,
        &report_rows
            .iter()
            .map(|r| r.report_id.0)
            .collect::<Vec<_>>()
    )
    .fetch_all(pool)
    .await
    .internal_context("failed to fetch delphi report issues")?;

    let issue_ids: Vec<DelphiReportIssueId> =
        issue_rows.iter().map(|i| i.id).collect();

    let detail_rows = sqlx::query!(
        r#"
        SELECT
            didws.id AS "id!: DelphiReportIssueDetailsId",
            didws.issue_id AS "issue_id!: DelphiReportIssueId",
            didws.key AS "key!: String",
            didws.jar AS "jar?: String",
            didws.file_path AS "file_path!: String",
            didws.data AS "data!: sqlx::types::Json<HashMap<String, serde_json::Value>>",
            didws.severity AS "severity!: DelphiSeverity",
            didws.local_status AS "local_status?: DelphiStatus",
            didws.global_status AS "global_status?: DelphiStatus",
            didws.status AS "status!: DelphiStatus"
        FROM delphi_issue_details_with_statuses didws
        WHERE
            didws.issue_id = ANY($1::bigint[])
            AND ($2 OR didws.severity != 'hidden')
        ORDER BY didws.issue_id, didws.id
        "#,
        &issue_ids.iter().map(|i| i.0).collect::<Vec<_>>(),
        include_hidden
    )
    .fetch_all(pool)
    .await
    .internal_context("failed to fetch delphi issue details")?;

    let versions_by_project: HashMap<DBProjectId, Vec<VersionQueryResult>> =
        versions
            .into_iter()
            .into_group_map_by(|v| v.inner.project_id);

    let files_by_version: HashMap<DBVersionId, Vec<FileRow>> = file_rows
        .into_iter()
        .map(|r| FileRow {
            file_id: r.file_id,
            version_id: r.version_id,
            url: r.url,
            filename: r.filename,
            size: r.size,
        })
        .into_group_map_by(|f| f.version_id);

    let reports_by_file: HashMap<DBFileId, Vec<DelphiReportRow>> = report_rows
        .into_iter()
        .map(|r| DelphiReportRow {
            report_id: r.report_id,
            file_id: r.file_id,
            created: r.created,
            severity: r.severity,
        })
        .into_group_map_by(|r| r.file_id);

    let issues_by_report: HashMap<DelphiReportId, Vec<DelphiReportIssueRow>> =
        issue_rows
            .into_iter()
            .map(|i| DelphiReportIssueRow {
                id: i.id,
                report_id: i.report_id,
                issue_type: i.issue_type,
            })
            .into_group_map_by(|i| i.report_id);

    let details_by_issue: HashMap<DelphiReportIssueId, Vec<ReportIssueDetail>> =
        detail_rows
            .into_iter()
            .map(|d| ReportIssueDetail {
                id: d.id,
                issue_id: d.issue_id,
                key: d.key,
                jar: d.jar,
                file_path: d.file_path,
                decompiled_source: None,
                data: d.data.0,
                severity: d.severity,
                local_status: d.local_status,
                global_status: d.global_status,
                status: d.status,
            })
            .into_group_map_by(|d| d.issue_id);

    let empty_versions: Vec<VersionQueryResult> = vec![];
    let empty_files: Vec<FileRow> = vec![];
    let empty_reports: Vec<DelphiReportRow> = vec![];
    let empty_issues: Vec<DelphiReportIssueRow> = vec![];
    let empty_details: Vec<ReportIssueDetail> = vec![];

    let mut project_reports = Vec::<ProjectReport>::new();

    for project_id in project_ids {
        let project_versions = versions_by_project
            .get(project_id)
            .unwrap_or(&empty_versions);

        let mut version_reports = Vec::new();

        for version_query in project_versions {
            let version_files = files_by_version
                .get(&version_query.inner.id)
                .unwrap_or(&empty_files);

            let mut file_reports = Vec::new();

            for file_row in version_files {
                let report_list = reports_by_file
                    .get(&file_row.file_id)
                    .unwrap_or(&empty_reports);

                for report_row in report_list {
                    let report_issues = issues_by_report
                        .get(&report_row.report_id)
                        .unwrap_or(&empty_issues);

                    let mut file_issues = Vec::new();

                    for issue_row in report_issues {
                        let issue_details = details_by_issue
                            .get(&issue_row.id)
                            .unwrap_or(&empty_details);

                        if issue_details.is_empty() {
                            continue;
                        }

                        file_issues.push(FileIssue {
                            id: issue_row.id,
                            report_id: issue_row.report_id,
                            issue_type: issue_row.issue_type.clone(),
                            details: issue_details.clone(),
                        });
                    }

                    if file_issues.is_empty() {
                        continue;
                    }

                    let severity = file_issues
                        .iter()
                        .flat_map(|issue| issue.details.iter())
                        .map(|detail| detail.severity)
                        .max()
                        .unwrap_or(report_row.severity);

                    file_reports.push(FileReport {
                        report_id: report_row.report_id,
                        file_id: FileId::from(file_row.file_id),
                        created: report_row.created,
                        flag_reason: FlagReason::Delphi,
                        severity,
                        file_name: file_row.filename.clone(),
                        file_size: file_row.size,
                        download_url: file_row.url.clone(),
                        issues: file_issues,
                    });
                }
            }

            version_reports.push(VersionReport {
                version_id: VersionId::from(version_query.inner.id),
                version_number: version_query.inner.version_number.clone(),
                files: file_reports,
            });
        }

        let max_severity = version_reports
            .iter()
            .flat_map(|vr| vr.files.iter())
            .map(|fr| fr.severity)
            .max();
        let project_report = ProjectReport {
            project_id: ProjectId::from(*project_id),
            max_severity,
            versions: version_reports,
        };

        project_reports.push(project_report);
    }

    Ok(project_reports)
}

/// Search projects awaiting technical review.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
	responses((status = OK, body = SearchResponse))
)]
#[post("/search")]
pub async fn search_projects(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    search_req: web::Json<SearchProjects>,
) -> Result<web::Json<SearchResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let sort_by = search_req.sort_by.to_string();
    let limit = search_req.limit.max(50);
    let offset = limit.saturating_mul(search_req.page);

    let limit =
        i64::try_from(limit).request_context("limit cannot fit into `i64`")?;
    let offset = i64::try_from(offset)
        .request_context("offset cannot fit into `i64`")?;

    let replied_to_filter = search_req.filter.replied_to.map(|r| match r {
        RepliedTo::Replied => "replied",
        RepliedTo::Unreplied => "unreplied",
    });

    let mut project_ids = Vec::<DBProjectId>::new();
    let mut thread_ids = Vec::<DBThreadId>::new();

    let rows = sqlx::query!(
        r#"
        SELECT
            m.id AS "project_id: DBProjectId",
            MIN(t.id) AS "thread_id!: DBThreadId"
        FROM mods m
        INNER JOIN delphi_tech_review_queue trq ON trq.project_id = m.id
        INNER JOIN threads t ON t.mod_id = m.id
        LEFT JOIN versions v ON v.mod_id = m.id
        LEFT JOIN files f ON f.version_id = v.id
        LEFT JOIN delphi_reports dr
            ON dr.file_id = f.id
            AND NOT EXISTS (
                SELECT 1
                FROM delphi_reports newer_dr
                WHERE
                    newer_dr.file_id = dr.file_id
                    AND newer_dr.delphi_version > dr.delphi_version
            )
        LEFT JOIN delphi_report_issues dri ON dri.report_id = dr.id
        LEFT JOIN delphi_issue_details_with_statuses didws
            ON didws.issue_id = dri.id
            AND didws.severity != 'hidden'
        LEFT JOIN threads_messages tm_last
            ON tm_last.thread_id = t.id
            AND tm_last.id = (
                SELECT id FROM threads_messages
                WHERE thread_id = t.id
                ORDER BY created DESC
                LIMIT 1
            )
        LEFT JOIN users u_last
            ON u_last.id = tm_last.author_id
        WHERE
            (
                cardinality($4::text[]) = 0
                OR (
                    'minecraft_java_server' = ANY($4::text[])
                    AND (
                        m.components ? 'minecraft_server'
                        OR m.components ? 'minecraft_java_server'
                    )
                )
                OR EXISTS (
                    SELECT 1
                    FROM versions type_v
                    INNER JOIN loaders_versions type_lv
                        ON type_lv.version_id = type_v.id
                    INNER JOIN loaders_project_types type_lpt
                        ON type_lpt.joining_loader_id = type_lv.loader_id
                    INNER JOIN project_types type_pt
                        ON type_pt.id = type_lpt.joining_project_type_id
                    WHERE
                        type_v.mod_id = m.id
                        AND type_pt.name = ANY($4::text[])
                        AND (
                            type_pt.name != 'modpack'
                            OR NOT (
                                m.components ? 'minecraft_server'
                                OR m.components ? 'minecraft_java_server'
                            )
                        )
                )
            )
            AND (m.in_review OR m.review_outcome = 'approved')
            AND (cardinality($6::text[]) = 0 OR m.review_outcome = ANY($6::text[]))
            AND (
                cardinality($7::text[]) = 0
                OR EXISTS (
                    SELECT 1
                    FROM versions issue_version
                    INNER JOIN files issue_file
                        ON issue_file.version_id = issue_version.id
                    INNER JOIN delphi_reports issue_report
                        ON issue_report.file_id = issue_file.id
                        AND NOT EXISTS (
                            SELECT 1
                            FROM delphi_reports newer_issue_report
                            WHERE
                                newer_issue_report.file_id = issue_report.file_id
                                AND newer_issue_report.delphi_version > issue_report.delphi_version
                        )
                    INNER JOIN delphi_report_issues issue
                        ON issue.report_id = issue_report.id
                    INNER JOIN delphi_issue_details_with_statuses detail
                        ON detail.issue_id = issue.id
                    WHERE
                        issue_version.mod_id = m.id
                        AND issue.issue_type = ANY($7::text[])
                        AND detail.severity != 'hidden'
                )
            )
            AND (
                $5::text IS NULL
                OR ($5::text = 'unreplied' AND (tm_last.id IS NULL OR u_last.role IS NULL OR u_last.role NOT IN ('moderator', 'admin')))
                OR ($5::text = 'replied' AND tm_last.id IS NOT NULL AND u_last.role IS NOT NULL AND u_last.role IN ('moderator', 'admin'))
            )
        GROUP BY m.id
        ORDER BY
            CASE WHEN $3 = 'created_asc'   THEN MIN(dr.created)  ELSE TO_TIMESTAMP(0)        END ASC,
            CASE WHEN $3 = 'created_desc'  THEN MIN(dr.created)  ELSE TO_TIMESTAMP(0)        END DESC,
            CASE WHEN $3 = 'severity_asc'  THEN COALESCE(MAX(didws.severity), 'low'::delphi_severity) ELSE 'low'::delphi_severity END ASC,
            CASE WHEN $3 = 'severity_desc' THEN COALESCE(MAX(didws.severity), 'low'::delphi_severity) ELSE 'low'::delphi_severity END DESC,
            -- tie-breaker: oldest reports
            MIN(dr.created) ASC
        LIMIT $1 OFFSET $2
        "#,
        limit,
        offset,
        &sort_by,
        &search_req.filter.project_type,
        replied_to_filter.as_deref(),
        &search_req
            .filter
            .review_outcome
            .iter()
            .map(|status| status.to_string())
            .collect::<Vec<_>>(),
        &search_req
            .filter
            .issue_type
    )
    .fetch_all(&**pool)
    .await
    .internal_context("failed to fetch projects")?;

    for row in rows {
        project_ids.push(row.project_id);
        thread_ids.push(row.thread_id);
    }

    let project_reports =
        fetch_project_reports(&project_ids, &pool, &redis, false)
            .await
            .api_context("fetching project reports")?;

    let projects = DBProject::get_many_ids(&project_ids, &**pool, &redis)
        .await
        .internal_context("failed to fetch projects")?
        .into_iter()
        .map(|project| {
            (
                ProjectId::from(project.inner.id),
                Project::from_db_unredacted(project),
            )
        })
        .collect::<HashMap<_, _>>();
    let db_threads = DBThread::get_many(&thread_ids, &**pool)
        .await
        .internal_context("failed to fetch threads")?;
    let thread_author_ids = db_threads
        .iter()
        .flat_map(|thread| {
            thread
                .messages
                .iter()
                .filter_map(|message| message.author_id)
                .chain(
                    thread.issues.iter().filter_map(|issue| issue.created_by),
                )
        })
        .collect::<Vec<_>>();
    let thread_authors =
        DBUser::get_many_ids(&thread_author_ids, &**pool, &redis)
            .await
            .internal_context("failed to fetch thread authors")?
            .into_iter()
            .map(From::from)
            .collect::<Vec<_>>();
    let threads = db_threads
        .into_iter()
        .map(|thread| {
            let thread = Thread::from(thread, thread_authors.clone(), &user);
            (thread.id, thread)
        })
        .collect::<HashMap<_, _>>();

    let project_list: Vec<Project> = projects.values().cloned().collect();

    let ownerships = get_projects_ownership(&project_list, &pool, &redis)
        .await
        .internal_context("failed to fetch project ownerships")?;
    let ownership = projects
        .keys()
        .copied()
        .zip(ownerships)
        .collect::<HashMap<_, _>>();

    Ok(web::Json(SearchResponse {
        project_reports,
        projects: projects
            .into_iter()
            .map(|(id, project)| {
                let effective_visibility = project.effective_visibility();
                (
                    id,
                    ProjectModerationInfo {
                        id,
                        thread_id: project.thread_id,
                        name: project.name,
                        visibility: project.visibility,
                        in_review: project.in_review,
                        review_outcome: project.review_outcome,
                        effective_visibility,
                        project_types: project.project_types,
                        icon_url: project.icon_url,
                    },
                )
            })
            .collect(),
        threads,
        ownership,
    }))
}

/// Get a project technical review report.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = inline(ProjectReportResponse)))
)]
#[get("/project/{id}")]
pub async fn get_project_report(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    path: web::Path<(ProjectId,)>,
) -> Result<web::Json<ProjectReportResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let (project_id,) = path.into_inner();
    let db_project_id = DBProjectId::from(project_id);

    let row = sqlx::query!(
        r#"
        SELECT t.id AS "thread_id: DBThreadId"
        FROM threads t
        WHERE t.mod_id = $1
        "#,
        db_project_id as _,
    )
    .fetch_optional(&**pool)
    .await
    .internal_context("failed to fetch thread")?
    .not_found_context("resource not found")?;

    let project_reports =
        fetch_project_reports(&[db_project_id], &pool, &redis, true)
            .await
            .api_context("fetching project reports")?;

    let project_report = project_reports.into_iter().next();

    let in_tech_review = sqlx::query_scalar!(
        r#"
		SELECT EXISTS (
			SELECT 1
			FROM delphi_tech_review_queue
			WHERE project_id = $1
		) AS "exists!"
		"#,
        db_project_id.0,
    )
    .fetch_one(&**pool)
    .await
    .internal_context("fetching project technical review membership")?;

    let db_threads = DBThread::get_many(&[row.thread_id], &**pool)
        .await
        .internal_context("failed to fetch thread")?;
    let thread_author_ids = db_threads
        .iter()
        .flat_map(|thread| {
            thread
                .messages
                .iter()
                .filter_map(|message| message.author_id)
                .chain(
                    thread.issues.iter().filter_map(|issue| issue.created_by),
                )
        })
        .collect::<Vec<_>>();
    let thread_authors =
        DBUser::get_many_ids(&thread_author_ids, &**pool, &redis)
            .await
            .internal_context("failed to fetch thread authors")?
            .into_iter()
            .map(From::from)
            .collect::<Vec<_>>();
    let threads = db_threads
        .into_iter()
        .map(|thread| {
            let thread = Thread::from(thread, thread_authors.clone(), &user);
            (thread.id, thread)
        })
        .collect::<HashMap<_, _>>();

    let thread = threads
        .get(&row.thread_id.into())
        .cloned()
        .not_found_context("resource not found")?;

    Ok(web::Json(ProjectReportResponse {
        project_report,
        in_tech_review,
        thread,
    }))
}

/// See [`submit_report`].
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct SubmitReport {
    /// Does the moderator think this report shows that the project is safe or
    /// unsafe?
    pub verdict: DelphiVerdict,
    /// Moderator message to send to the thread when rejecting the project.
    pub message: Option<String>,
}

/// Submit a technical review verdict.
///
/// Before this is called, all issues for this project's reports must have been
/// marked as either safe or unsafe. Otherwise, this will error with
/// A request error is returned with the issue detail IDs which are still
/// unmarked.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = NO_CONTENT))
)]
#[post("/submit/{project_id}")]
pub async fn submit_report(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    search_state: web::Data<SearchState>,
    web::Json(submit_report): web::Json<SubmitReport>,
    path: web::Path<(ProjectId,)>,
    mutations: web::Data<ProjectMutations>,
) -> Result<(), ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating API request")?;
    let (project_id,) = path.into_inner();
    let project_id = DBProjectId::from(project_id);

    let mut txn = pool
        .begin()
        .await
        .internal_context("failed to begin transaction")?;

    sqlx::query!(
        r#"
        SELECT id
        FROM mods
        WHERE id = $1
        FOR UPDATE
        "#,
        project_id as DBProjectId,
    )
    .fetch_optional(&mut txn)
    .await
    .internal_context("locking project for technical review submission")?
    .not_found_context("project not found")?;

    let issue_details = sqlx::query!(
        r#"
        WITH delphi_versions AS (
            SELECT files.id, MAX(reports.delphi_version) AS version FROM delphi_reports reports
            JOIN files ON files.id = reports.file_id
            JOIN versions ON versions.id = files.version_id
            WHERE versions.mod_id = $1
            GROUP BY files.id
        )
        SELECT
            statuses.id AS "issue_detail_id!",
            statuses.status AS "status!: DelphiStatus"
        FROM delphi_issue_details_with_statuses statuses
        JOIN delphi_report_issues issues ON issues.id = statuses.issue_id
        JOIN delphi_reports reports ON reports.id = issues.report_id
        JOIN delphi_versions versions ON versions.id = reports.file_id
        WHERE
            statuses.project_id = $1 AND
            statuses.severity != 'hidden' AND
            versions.version = reports.delphi_version
        "#,
        project_id as _,
    )
    .fetch_all(&mut txn)
    .await
    .internal_context("failed to fetch issue verdicts")?;

    let pending_issue_details = issue_details
        .iter()
        .filter(|detail| detail.status == DelphiStatus::Pending)
        .map(|detail| DelphiReportIssueDetailsId(detail.issue_detail_id))
        .collect_vec();
    if !pending_issue_details.is_empty() {
        return Err(ApiError::Request(anyhow!(
            "report still has issue details with no verdict: {pending_issue_details:?}"
        )));
    }

    let safe_issues = issue_details
        .iter()
        .filter(|detail| detail.status == DelphiStatus::Safe)
        .count() as u64;
    let unsafe_issues = issue_details
        .iter()
        .filter(|detail| detail.status == DelphiStatus::Unsafe)
        .count() as u64;

    let record = sqlx::query!(
        r#"
        SELECT t.id AS "thread_id: DBThreadId"
        FROM mods m
        INNER JOIN threads t ON t.mod_id = m.id
        WHERE m.id = $1
        "#,
        project_id as _,
    )
    .fetch_one(&mut txn)
    .await
    .internal_context("failed to update reports")?;

    if let Some(body) = submit_report.message {
        ThreadMessageBuilder {
            author_id: Some(user.user.id.into()),
            body: MessageBody::Text {
                body,
                private: true,
                replying_to: None,
                associated_images: Vec::new(),
            },
            thread_id: record.thread_id,
            hide_identity: user.scopes.contains(Scopes::MODERATION_WRITE),
        }
        .insert(&mut txn)
        .await
        .internal_context("failed to add moderator message")?;
    }

    let verdict = submit_report.verdict;
    ThreadMessageBuilder {
        author_id: Some(user.user.id.into()),
        body: MessageBody::TechReview {
            verdict,
            safe_issues: Some(safe_issues),
            unsafe_issues: Some(unsafe_issues),
        },
        thread_id: record.thread_id,
        hide_identity: user.scopes.contains(Scopes::MODERATION_WRITE),
    }
    .insert(&mut txn)
    .await
    .internal_context("failed to add tech review message")?;

    if verdict == DelphiVerdict::Unsafe {
        let record = sqlx::query!(
            r#"
            WITH old AS (
              SELECT id, visibility, in_review, review_outcome
              FROM mods
              WHERE id = $2
            ),
            updated AS (
              UPDATE mods
              SET review_outcome = $1, in_review = FALSE
              FROM threads t
              WHERE
                mods.id = $2
                AND t.mod_id = mods.id
              RETURNING mods.id, t.id AS thread_id
            )
            SELECT
              updated.thread_id AS "thread_id: DBThreadId",
              old.visibility AS "old_visibility!",
              old.in_review AS "old_in_review!",
              old.review_outcome AS "old_review_outcome!"
            FROM updated
            INNER JOIN old ON old.id = updated.id
            "#,
            ReviewOutcome::Rejected.as_str(),
            project_id as _,
        )
        .fetch_one(&mut txn)
        .await
        .internal_context("failed to mark project as rejected")?;

        if record.old_in_review {
            DBProject::record_history(
                project_id,
                Some(user.user.id.into()),
                ProjectDelta::ChangeInReview {
                    from: true,
                    to: false,
                },
                &mut txn,
            )
            .await
            .internal_context("recording technical review in-review history")?;
        }

        let old_review_outcome =
            ReviewOutcome::from_string(&record.old_review_outcome);
        if old_review_outcome != ReviewOutcome::Rejected {
            DBProject::record_history(
                project_id,
                Some(user.user.id.into()),
                ProjectDelta::ChangeReviewOutcome {
                    from: old_review_outcome,
                    to: ReviewOutcome::Rejected,
                    reason: None,
                },
                &mut txn,
            )
            .await
            .internal_context("recording technical review outcome history")?;
        }

        ThreadMessageBuilder {
            author_id: Some(user.user.id.into()),
            body: MessageBody::StatusChange {
                new_status: LegacyProjectStatus::Rejected,
                old_status:
                    crate::routes::v3::projects::mutation::legacy_status(
                        ProjectVisibility::from_string(&record.old_visibility),
                        record.old_in_review,
                        ReviewOutcome::from_string(&record.old_review_outcome),
                    ),
            },
            thread_id: record.thread_id,
            hide_identity: user.scopes.contains(Scopes::MODERATION_WRITE),
        }
        .insert(&mut txn)
        .await
        .internal_context("failed to add tech review message")?;
    }

    let mut prepared = if verdict == DelphiVerdict::Unsafe {
        Some(
            crate::routes::v3::projects::mutation::prepare_mutations(
                &[project_id],
                &mut txn,
                &pool,
                &redis,
                Some(&user),
            )
            .await?,
        )
    } else {
        None
    };

    let removed = sqlx::query!(
        r#"
        DELETE FROM delphi_tech_review_queue
        WHERE project_id = $1
        "#,
        project_id as DBProjectId,
    )
    .execute(&mut txn)
    .await
    .internal_context("failed to remove project from technical review queue")?;

    if prepared.is_none() && removed.rows_affected() > 0 {
        prepared = Some(crate::routes::v3::projects::mutation::prepare_technical_review_exits(
            &[project_id],
            AutoApprovalCause::ModeratorTechnicalReviewPass {
                user_id: user.user.id,
            },
            &mut txn,
            &pool,
            &redis,
		).await?);
    }

    if let Some(prepared) = prepared {
        prepared.commit(txn, &redis, &mutations).await?;
        if verdict == DelphiVerdict::Unsafe {
            search_state
                .queue
                .push_project_change(project_id.into())
                .await;
        }
    } else {
        txn.commit()
            .await
            .internal_context("failed to commit transaction")?;
    }

    Ok(())
}

/// See [`update_issue`].
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct UpdateIssue {
    /// ID of the issue detail to update.
    pub detail_id: DelphiReportIssueDetailsId,
    /// What the moderator has decided the outcome of this issue is.
    ///
    /// `pending` removes the project-local verdict for this issue detail.
    pub verdict: DelphiStatus,
}

/// See [`update_global_issue_details`].
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct UpdateGlobalIssue {
    /// Key of the issue detail to update globally.
    pub detail_key: String,
    /// What the moderator has decided the outcome of this issue is globally.
    ///
    /// `pending` removes the global verdict for this issue detail key.
    pub verdict: DelphiStatus,
}

/// Update technical review issue details.
///
/// This will not automatically reject the project for malware, but just flag
/// this issue with a verdict.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = NO_CONTENT))
)]
#[patch("/issue-detail")]
pub async fn update_issue_details(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    update_reqs: web::Json<Vec<UpdateIssue>>,
    mutations: web::Data<ProjectMutations>,
) -> Result<(), ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("updating database records for `update_issue_details`")?;

    let mut txn = pool
        .begin()
        .await
        .internal_context("failed to start transaction")?;

    let updates = update_reqs.into_inner();
    let detail_ids = updates.iter().map(|u| u.detail_id.0).collect::<Vec<_>>();
    let verdicts = updates
        .iter()
        .map(|u| match u.verdict {
            DelphiStatus::Safe => "safe".to_string(),
            DelphiStatus::Unsafe => "unsafe".to_string(),
            DelphiStatus::Pending => "pending".to_string(),
        })
        .collect::<Vec<_>>();

    let record = sqlx::query!(
        r#"
        WITH incoming AS (
            SELECT *
            FROM unnest($1::bigint[], $2::text[]) WITH ORDINALITY
                AS u(detail_id, verdict, ord)
        ),
        incoming_details AS (
            SELECT *
            FROM delphi_issue_details_with_statuses didws
            WHERE didws.id = ANY($1::bigint[])
        ),
        resolved AS (
            SELECT
                i.ord,
                didws.project_id,
                didws.key AS detail_key,
                i.verdict
            FROM incoming i
            INNER JOIN incoming_details didws ON didws.id = i.detail_id
        ),
        validated AS (
            SELECT
                (SELECT COUNT(*) FROM incoming) AS incoming_count,
                (SELECT COUNT(*) FROM resolved) AS resolved_count
        ),
        latest AS (
            SELECT DISTINCT ON (project_id, detail_key)
                project_id,
                detail_key,
                verdict
            FROM resolved
            ORDER BY project_id, detail_key, ord DESC
        ),
        deleted AS (
            DELETE FROM delphi_issue_detail_verdicts didv
            USING latest
            WHERE
                didv.project_id = latest.project_id
                AND didv.detail_key = latest.detail_key
                AND latest.verdict = 'pending'
            RETURNING 1
        ),
        upserted AS (
            INSERT INTO delphi_issue_detail_verdicts (
                project_id,
                detail_key,
                verdict,
                updated_at
            )
            SELECT
                project_id,
                detail_key,
                verdict::delphi_report_issue_status,
                NOW()
            FROM latest
            WHERE verdict != 'pending'
            ON CONFLICT (project_id, detail_key)
            DO UPDATE SET
                verdict = EXCLUDED.verdict,
                updated_at = EXCLUDED.updated_at
            RETURNING 1
        )
        SELECT
            (v.incoming_count = v.resolved_count) AS "all_found!",
            (SELECT COUNT(*) FROM upserted) AS "upserted_count!"
        FROM validated v
        "#,
        &detail_ids,
        &verdicts,
    )
    .fetch_one(&mut txn)
    .await
    .internal_context("failed to update issue details")?;

    if !record.all_found {
        return Err(ApiError::Request(anyhow!("issue detail does not exist")));
    }

    let affected_projects = sqlx::query!(
        r#"
        SELECT DISTINCT didws.project_id AS "project_id!: DBProjectId"
        FROM delphi_issue_details_with_statuses didws
        WHERE didws.id = ANY($1::bigint[])
        "#,
        &detail_ids,
    )
    .fetch_all(&mut txn)
    .await
    .internal_context(
        "failed to fetch projects affected by issue detail updates",
    )?;

    let affected_project_ids = affected_projects
        .into_iter()
        .map(|row| row.project_id)
        .collect::<Vec<_>>();

    let exited_projects = tech_review_queue::sync_projects(
        &affected_project_ids,
        tech_review_queue::TechReviewRemovalReason::RulesChanged,
        &mut txn,
    )
    .await
    .api_context("executing `tech_review_queue::sync_projects`")?;

    let prepared =
        crate::routes::v3::projects::mutation::prepare_technical_review_exits(
            &exited_projects,
            AutoApprovalCause::LocalVerdictsUpdated {
                user_id: user.user.id,
            },
            &mut txn,
            &pool,
            &redis,
        )
        .await?;
    prepared.commit(txn, &redis, &mutations).await?;

    Ok(())
}

/// Update global technical review issue detail verdicts.
///
/// This marks every issue detail with a matching key as safe or unsafe, or
/// unsets the global verdict with `pending`.
#[utoipa::path(
	context_path = "/moderation/tech-review",
	tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = NO_CONTENT))
)]
#[post("/global-traces")]
pub async fn update_global_issue_details(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    update_reqs: web::Json<Vec<UpdateGlobalIssue>>,
    mutations: web::Data<ProjectMutations>,
) -> Result<(), ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context(
        "updating database records for `update_global_issue_details`",
    )?;

    let updates = update_reqs.into_inner();

    if updates.iter().any(|u| {
        u.detail_key.is_empty() || u.detail_key.starts_with("<no-key-")
    }) {
        return Err(ApiError::Request(anyhow!(
            "detail key cannot be empty or generated fallback key"
        )));
    }

    let detail_keys = updates
        .iter()
        .map(|u| u.detail_key.clone())
        .collect::<Vec<_>>();
    let verdicts = updates
        .iter()
        .map(|u| match u.verdict {
            DelphiStatus::Safe => "safe".to_string(),
            DelphiStatus::Unsafe => "unsafe".to_string(),
            DelphiStatus::Pending => "pending".to_string(),
        })
        .collect::<Vec<_>>();

    let mut txn = pool
        .begin()
        .await
        .internal_context("failed to start transaction")?;

    sqlx::query!(
        r#"
        WITH incoming AS (
            SELECT *
            FROM unnest($1::text[], $2::text[]) WITH ORDINALITY
                AS u(detail_key, verdict, ord)
        ),
        latest AS (
            SELECT DISTINCT ON (detail_key)
                detail_key,
                verdict
            FROM incoming
            ORDER BY detail_key, ord DESC
        ),
        deleted AS (
            DELETE FROM delphi_global_detail_verdicts dgdv
            USING latest
            WHERE
                dgdv.detail_key = latest.detail_key
                AND latest.verdict = 'pending'
            RETURNING 1
        )
        INSERT INTO delphi_global_detail_verdicts (
            detail_key,
            verdict,
            updated_at
        )
        SELECT
            detail_key,
            verdict::delphi_report_issue_status,
            NOW()
        FROM latest
        WHERE verdict != 'pending'
        ON CONFLICT (detail_key)
        DO UPDATE SET
            verdict = EXCLUDED.verdict,
            updated_at = EXCLUDED.updated_at
        "#,
        &detail_keys,
        &verdicts,
    )
    .execute(&mut txn)
    .await
    .internal_context("failed to update global issue details")?;

    let affected_projects = sqlx::query!(
        r#"
        SELECT DISTINCT detail.project_id AS "project_id!: DBProjectId"
        FROM delphi_issue_details_with_statuses detail
        WHERE detail.key = ANY($1::text[])
        "#,
        &detail_keys,
    )
    .fetch_all(&mut txn)
    .await
    .internal_context(
        "failed to fetch projects affected by global detail updates",
    )?;

    let exited_projects = tech_review_queue::sync_projects(
        &affected_projects
            .into_iter()
            .map(|row| row.project_id)
            .collect::<Vec<_>>(),
        tech_review_queue::TechReviewRemovalReason::RulesChanged,
        &mut txn,
    )
    .await
    .api_context("executing `tech_review_queue::sync_projects`")?;

    let prepared =
        crate::routes::v3::projects::mutation::prepare_technical_review_exits(
            &exited_projects,
            AutoApprovalCause::GlobalVerdictsUpdated {
                user_id: user.user.id,
            },
            &mut txn,
            &pool,
            &redis,
        )
        .await?;
    prepared.commit(txn, &redis, &mutations).await?;

    Ok(())
}

/// A user's project that is in review or rejected because the
/// most recent technical review verdict posted to its thread was `unsafe`.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct FlaggedProject {
    pub project_id: ProjectId,
    pub thread_id: ThreadId,
    pub visibility: ProjectVisibility,
    pub in_review: bool,
    pub review_outcome: ReviewOutcome,
    pub effective_visibility: ProjectVisibility,
    /// The `tech_review` message that carried the `unsafe` verdict.
    pub message_id: ThreadMessageId,
    /// When that verdict was posted.
    pub reviewed: DateTime<Utc>,
}

/// Get all of a user's in-review or rejected projects whose most recent
/// `tech_review` thread message was an `unsafe` verdict.
#[utoipa::path(
    context_path = "/moderation/tech-review",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = Vec<FlaggedProject>))
)]
#[get("/user/{user_id}/flagged-projects")]
pub async fn get_user_flagged_projects(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Vec<FlaggedProject>>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let target_user = DBUser::get(&info.into_inner().0, &**pool, &redis)
        .await
        .internal_context("fetching user from database")?
        .not_found_context("resource not found")?;

    let flagged =
        user_flagged_projects(target_user.id, &**pool, &redis).await?;

    Ok(web::Json(flagged))
}

/// Get all of multiple users' in-review or rejected projects whose most
/// recent `tech_review` thread message was an `unsafe` verdict. Users that
/// don't exist are silently omitted from the response; users that exist
/// but have no matching projects are included with an empty list.
#[utoipa::path(
    context_path = "/moderation/tech-review",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("ids" = String, Query)),
    responses((status = OK, body = HashMap<UserId, Vec<FlaggedProject>>))
)]
#[get("/users/flagged-projects")]
pub async fn get_users_flagged_projects(
    req: HttpRequest,
    ids: web::Query<UserIds>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<HashMap<UserId, Vec<FlaggedProject>>>, ApiError> {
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

    let target_users = DBUser::get_many(&user_ids, &**pool, &redis)
        .await
        .internal_context("fetching users from database")?;

    let pool_ref = &**pool;
    let redis_ref = &*redis;

    let flagged_by_user =
        try_join_all(target_users.into_iter().map(|target_user| async move {
            let flagged =
                user_flagged_projects(target_user.id, pool_ref, redis_ref)
                    .await?;

            Ok::<_, ApiError>((UserId::from(target_user.id), flagged))
        }))
        .await?
        .into_iter()
        .collect::<HashMap<_, _>>();

    Ok(web::Json(flagged_by_user))
}

/// Get all of an organization's in-review or rejected projects whose most
/// recent `tech_review` thread message was an `unsafe` verdict.
#[utoipa::path(
    context_path = "/moderation/tech-review",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = Vec<FlaggedProject>))
)]
#[get("/organization/{organization_id}/flagged-projects")]
pub async fn get_organization_flagged_projects(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Vec<FlaggedProject>>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating API request")?;

    let target_org = DBOrganization::get(&info.into_inner().0, &**pool, &redis)
        .await
        .internal_context("fetching organization from database")?
        .not_found_context("resource not found")?;

    let flagged =
        organization_flagged_projects(target_org.id, &**pool, &redis).await?;

    Ok(web::Json(flagged))
}

/// Get all of multiple organizations' in-review or rejected projects
/// whose most recent `tech_review` thread message was an `unsafe` verdict.
/// Organizations that don't exist are silently omitted from the response;
/// organizations that exist but have no matching projects are included
/// with an empty list.
#[utoipa::path(
    context_path = "/moderation/tech-review",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("ids" = String, Query)),
    responses((status = OK, body = HashMap<OrganizationId, Vec<FlaggedProject>>))
)]
#[get("/organizations/flagged-projects")]
pub async fn get_organizations_flagged_projects(
    req: HttpRequest,
    ids: web::Query<OrganizationIds>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<HashMap<OrganizationId, Vec<FlaggedProject>>>, ApiError> {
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

    let target_orgs =
        DBOrganization::get_many(&organization_ids, &**pool, &redis)
            .await
            .internal_context("fetching organizations from database")?;

    let pool_ref = &**pool;
    let redis_ref = &*redis;

    let flagged_by_org =
        try_join_all(target_orgs.into_iter().map(|target_org| async move {
            let flagged = organization_flagged_projects(
                target_org.id,
                pool_ref,
                redis_ref,
            )
            .await?;

            Ok::<_, ApiError>((OrganizationId::from(target_org.id), flagged))
        }))
        .await?
        .into_iter()
        .collect::<HashMap<_, _>>();

    Ok(web::Json(flagged_by_org))
}

/// Finds a single user's in-review or rejected projects whose most recent
/// `tech_review` thread message was an `unsafe` verdict. Shared by the
/// single- and multi-user flagged-projects endpoints and project flag rules.
pub(crate) async fn user_flagged_projects<'a, E>(
    user_id: DBUserId,
    pool: E,
    redis: &RedisPool,
) -> Result<Vec<FlaggedProject>, ApiError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>
        + crate::database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    let project_ids = DBUser::get_projects(user_id, pool, redis)
        .await
        .internal_context("fetching user's projects from database")?;

    flagged_projects_among(&project_ids, pool, redis).await
}

/// Finds a single organization's in-review or rejected projects whose
/// most recent `tech_review` thread message was an `unsafe` verdict.
/// Shared by the single- and multi-organization flagged-projects
/// endpoints.
async fn organization_flagged_projects<'a, E>(
    organization_id: DBOrganizationId,
    pool: E,
    redis: &RedisPool,
) -> Result<Vec<FlaggedProject>, ApiError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>
        + crate::database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    let project_ids = DBOrganization::get_projects(organization_id, pool)
        .await
        .internal_context("fetching project IDs from database")?;

    flagged_projects_among(&project_ids, pool, redis).await
}

/// Finds in-review or rejected projects (from the given ids) whose most
/// recent `tech_review` thread message was an `unsafe` verdict. Shared by
/// the user- and organization-scoped flagged-projects helpers above.
async fn flagged_projects_among<'a, E>(
    project_ids: &[DBProjectId],
    pool: E,
    redis: &RedisPool,
) -> Result<Vec<FlaggedProject>, ApiError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>
        + crate::database::Acquire<'a, Database = sqlx::Postgres>
        + Copy,
{
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }

    // Only in-review or rejected projects are relevant, so narrow down
    // before pulling any thread data.
    let candidate_projects = DBProject::get_many_ids(project_ids, pool, redis)
        .await
        .internal_context("fetching projects from database")?
        .into_iter()
        .filter(|project| {
            project.inner.in_review
                || project.inner.review_outcome == ReviewOutcome::Rejected
        })
        .collect::<Vec<_>>();

    if candidate_projects.is_empty() {
        return Ok(Vec::new());
    }

    let thread_ids = candidate_projects
        .iter()
        .map(|project| project.thread_id)
        .collect::<Vec<_>>();

    let threads = DBThread::get_many(&thread_ids, pool)
        .await
        .internal_context("fetching threads from database")?
        .into_iter()
        .map(|thread| (thread.id, thread))
        .collect::<HashMap<_, _>>();

    Ok(candidate_projects
        .into_iter()
        .filter_map(|project| {
            let thread = threads.get(&project.thread_id)?;

            // `DBThread::get_many` returns messages sorted oldest-first, so
            // walking backwards finds the most recent `tech_review` entry
            // regardless of what (if anything) was posted after it.
            let last_review = thread.messages.iter().rev().find(|message| {
                matches!(message.body, MessageBody::TechReview { .. })
            })?;

            let verdict = match &last_review.body {
                MessageBody::TechReview { verdict, .. } => *verdict,
                _ => return None,
            };

            if verdict != DelphiVerdict::Unsafe {
                return None;
            }

            Some(FlaggedProject {
                project_id: project.inner.id.into(),
                thread_id: project.thread_id.into(),
                visibility: project.inner.visibility,
                in_review: project.inner.in_review,
                review_outcome: project.inner.review_outcome,
                effective_visibility: project.inner.effective_visibility(),
                message_id: last_review.id.into(),
                reviewed: last_review.created,
            })
        })
        .collect())
}
