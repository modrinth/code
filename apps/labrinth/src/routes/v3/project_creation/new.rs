use crate::routes::v3::projects::mutation::ProjectMutations;
use actix_http::StatusCode;
use actix_web::{HttpRequest, HttpResponse, ResponseError, put, web};
use anyhow::anyhow;
use chrono::Utc;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use validator::Validate;
use xredis::RedisPool;

use crate::{
    auth::{get_user_from_headers, require_verified_email},
    database::{
        PgPool,
        models::{
            self, DBOrganization, DBProject, DBTeamMember, DBUser,
            project_item::ProjectBuilder, thread_item::ThreadBuilder,
            version_item::VersionBuilder,
        },
    },
    file_hosting::FileHost,
    models::{
        exp::{self, ProjectComponentKind, component::ComponentRelationError},
        ids::ProjectId,
        pats::Scopes,
        projects::{
            MonetizationStatus, ProjectDelta, ReviewOutcome, VersionStatus,
            VersionType,
        },
        teams::{OrganizationPermissions, ProjectPermissions},
        threads::ThreadType,
        v3::user_limits::UserLimits,
    },
    queue::session::AuthQueue,
    routes::ApiError,
    search::SearchState,
    util::{
        error::Context, kafka::KafkaClientState,
        validate::validation_errors_to_string,
    },
};

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(create);
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error("project limit reached")]
    LimitReached,
    #[error("daily project creation limit reached")]
    DailyProjectLimitReached,
    #[error("project version limit reached")]
    ProjectVersionLimitReached,
    #[error("invalid component kinds")]
    ComponentKinds(ComponentRelationError<ProjectComponentKind>),
    #[error("failed to validate request: {0}")]
    Validation(String),
    #[error("slug collision")]
    SlugCollision,
    #[error(transparent)]
    Api(#[from] ApiError),
}

impl CreateError {
    pub fn as_api_error(&self) -> crate::models::error::ApiError<'_> {
        match self {
            Self::LimitReached
            | Self::DailyProjectLimitReached
            | Self::ProjectVersionLimitReached => {
                crate::models::error::ApiError {
                    error: "limit_reached",
                    description: self.to_string(),
                    details: None,
                }
            }
            Self::ComponentKinds(err) => crate::models::error::ApiError {
                error: "component_kinds",
                description: format!("{self}: {err}"),
                details: Some(
                    serde_json::to_value(err)
                        .expect("should never fail to serialize"),
                ),
            },
            Self::Validation(_) => crate::models::error::ApiError {
                error: "validation",
                description: self.to_string(),
                details: None,
            },
            Self::SlugCollision => crate::models::error::ApiError {
                error: "slug_collision",
                description: self.to_string(),
                details: None,
            },
            Self::Api(err) => err.as_api_error(),
        }
    }
}

impl ResponseError for CreateError {
    fn status_code(&self) -> actix_http::StatusCode {
        match self {
            Self::LimitReached
            | Self::DailyProjectLimitReached
            | Self::ProjectVersionLimitReached
            | Self::ComponentKinds(_)
            | Self::Validation(_)
            | Self::SlugCollision => StatusCode::BAD_REQUEST,
            Self::Api(err) => err.status_code(),
        }
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(self.as_api_error())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate, utoipa::ToSchema)]
pub struct ProjectCreate {
    #[validate(nested)]
    pub base: exp::base::Project,
    #[serde(flatten)]
    #[validate(nested)]
    pub components: exp::ProjectEdit,
}

/// Create a project from components.
///
/// Components must include `base` ([`exp::base::Project`]), and at least one
/// other component.
#[utoipa::path(
	context_path = "/project",
	tag = "projects", responses((status = OK, body = ProjectId))
)]
#[put("")]
pub async fn create(
    req: HttpRequest,
    db: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    file_host: web::Data<dyn FileHost>,
    session_queue: web::Data<AuthQueue>,
    kafka_client: web::Data<KafkaClientState>,
    search_state: web::Data<SearchState>,
    web::Json(create): web::Json<ProjectCreate>,
    mutations: web::Data<ProjectMutations>,
) -> Result<web::Json<ProjectId>, CreateError> {
    // check that the user can make a project
    let user = get_user_from_headers(
        &req,
        &**db,
        &redis,
        &session_queue,
        Scopes::PROJECT_CREATE,
    )
    .await
    .auth_context("authenticating project creator")?;

    require_verified_email(&user.user)?;

    let limits = UserLimits::get_for_projects(&user, &db)
        .await
        .internal_context("fetching project limits")?;
    if limits.current >= limits.max {
        return Err(CreateError::LimitReached);
    }

    let daily_limits =
        UserLimits::get_for_projects_per_day(&user, Utc::now(), &db)
            .await
            .internal_context("fetching daily project limits")?;
    if daily_limits.current >= daily_limits.max {
        return Err(CreateError::DailyProjectLimitReached);
    }

    // check if the given details are valid

    create.validate().map_err(|err| {
        CreateError::Validation(validation_errors_to_string(err, None))
    })?;

    let ProjectCreate { base, components } = create;

    exp::component::kinds_valid(
        &components.component_kinds(),
        &exp::PROJECT_COMPONENT_RELATIONS,
    )
    .map_err(CreateError::ComponentKinds)?;

    // get component-specific data
    // use struct destructor syntax, so we get a compile error
    // if we add a new field and don't add it here
    let exp::base::Project {
        name,
        slug,
        summary,
        description,
        visibility,
        requested_status,
        organization_id,
    } = base;
    let visibility = requested_status
        .map(|status| {
            status
                .visibility()
                .request_context("invalid requested project status")
        })
        .transpose()?
        .unwrap_or(visibility);

    // check if this won't conflict with an existing project

    let mut txn = db
        .begin()
        .await
        .internal_context("failed to begin transaction")?;

    let same_slug_record = sqlx::query!(
        "SELECT EXISTS(
            SELECT 1 FROM mods WHERE slug = $1 OR text_id_lower = $1
        )",
        slug.to_lowercase()
    )
    .fetch_one(&mut txn)
    .await
    .internal_context("failed to query if slug already exists")?;

    if same_slug_record.exists.unwrap_or(false) {
        return Err(CreateError::SlugCollision);
    }

    // create project and supporting records in db

    let team = if let Some(organization_id) = organization_id {
        let org = DBOrganization::get_id(organization_id.into(), &**db, &redis)
            .await
            .internal_context("failed to get organization")?
            .request_context("invalid organization ID")?;

        let team_member = DBTeamMember::get_from_user_id(
            org.team_id,
            user.user.id.into(),
            &**db,
        )
        .await
        .internal_context(
            "failed to get team member of user for organization",
        )?;

        let perms = OrganizationPermissions::get_permissions_by_scopes(
            user.scopes,
            &team_member,
        );

        if !perms
            .is_some_and(|p| p.contains(OrganizationPermissions::ADD_PROJECT))
        {
            return Err(ApiError::Auth(anyhow!(
                "no permission to create projects in this organization"
            ))
            .into());
        }

        models::team_item::TeamBuilder {
            members: Vec::new(),
        }
    } else {
        let members = vec![models::team_item::TeamMemberBuilder {
            user_id: user.user.id.into(),
            role: crate::models::teams::DEFAULT_ROLE.to_owned(),
            is_owner: true,
            permissions: ProjectPermissions::all(),
            organization_permissions: None,
            accepted: true,
            payouts_split: Decimal::ONE_HUNDRED,
            ordering: 0,
        }];

        models::team_item::TeamBuilder { members }
    };
    let team_id = team
        .insert(&mut txn)
        .await
        .internal_context("failed to insert team")?;

    let project_id: ProjectId = models::generate_project_id(&mut txn)
        .await
        .internal_context("failed to generate project ID")?
        .into();

    // TODO: special casing certain components
    let mut monetization_status = MonetizationStatus::Monetized;
    let mut version_builder = None::<VersionBuilder>;

    if components.minecraft_server.is_some() {
        let version_limits = UserLimits::get_for_versions_per_project(
            &user,
            project_id.into(),
            &db,
        )
        .await
        .internal_context("fetching project version limits")?;
        if version_limits.current >= version_limits.max {
            return Err(CreateError::ProjectVersionLimitReached);
        }

        // servers are not part of the monetization pool;
        // they generate no payouts for their owners
        monetization_status = MonetizationStatus::ForceDemonetized;

        // servers may never have a version added, if e.g. they are a vanilla server
        // but we need at least 1 version on this project for certain features,
        // like search indexing, to work.
        // so we generate a synthetic initial version.
        let version_id = models::generate_version_id(&mut txn)
            .await
            .internal_context("failed to generate project ID")?;
        version_builder = Some(VersionBuilder {
            version_id,
            project_id: project_id.into(),
            author_id: user.user.id.into(),
            name: "__synthetic".into(),
            version_number: String::new(),
            changelog: String::new(),
            files: Vec::new(),
            dependencies: Vec::new(),
            loaders: Vec::new(),
            version_type: VersionType::Release.to_string(),
            featured: false,
            status: VersionStatus::Listed,
            requested_status: None,
            ordering: None,
            components: exp::VersionSerial::default(),
        });
    }

    let project_builder = ProjectBuilder {
        project_id: project_id.into(),
        team_id,
        organization_id: organization_id.map(From::from),
        name: name.clone(),
        summary: summary.clone(),
        description: description.clone(),
        icon_url: None,
        raw_icon_url: None,
        license_url: None,
        categories: vec![],
        additional_categories: vec![],
        initial_versions: vec![],
        visibility,
        in_review: false,
        review_outcome: ReviewOutcome::NeverReviewed,
        license: "LicenseRef-Unknown".into(),
        slug: Some(slug.clone()),
        link_urls: vec![],
        gallery_items: vec![],
        color: None,
        monetization_status,
        components: components
            .create()
            .request_context("failed to create components")?,
    };

    let mut delphi_scan_files = Vec::new();
    project_builder
        .insert(&mut txn, &redis, &**file_host, &mut delphi_scan_files)
        .await
        .map_err(|err| {
            if models::project_item::is_slug_collision(&err) {
                CreateError::SlugCollision
            } else {
                ApiError::Internal(err.context("failed to insert project"))
                    .into()
            }
        })?;
    DBProject::record_history(
        project_id.into(),
        Some(user.user.id.into()),
        ProjectDelta::Created,
        &mut txn,
    )
    .await
    .internal_context("failed to record project creation history")?;

    if let Some(version_builder) = version_builder {
        version_builder
            .insert(&mut txn, &redis, &**file_host, &mut delphi_scan_files)
            .await
            .internal_context("failed to insert initial version")?;
    }

    DBUser::clear_project_cache(&[user.user.id.into()], &redis)
        .await
        .internal_context("failed to clear user project cache")?;

    ThreadBuilder {
        type_: ThreadType::Project,
        members: vec![],
        project_id: Some(project_id.into()),
        report_id: None,
    }
    .insert(&mut txn)
    .await
    .internal_context("failed to insert thread")?;

    let prepared = super::super::projects::mutation::prepare_mutations(
        &[project_id.into()],
        &mut txn,
        &db,
        &redis,
        Some(&user),
    )
    .await?;
    prepared
        .commit_with_post_commit(txn, &redis, &mutations, async {
            crate::queue::delphi_scan::publish_new_files(
                &kafka_client,
                &delphi_scan_files,
            )
            .await;
            search_state.queue.push_project_change(project_id).await;
        })
        .await?;

    Ok(web::Json(project_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::projects::ProjectVisibility;

    fn project_create_with_slug(slug: &str) -> ProjectCreate {
        ProjectCreate {
            base: exp::base::Project {
                name: "test project".into(),
                slug: slug.into(),
                summary: "test summary".into(),
                description: String::new(),
                visibility: ProjectVisibility::Public,
                requested_status: None,
                organization_id: None,
            },
            components: exp::ProjectEdit {
                minecraft_mod: None,
                minecraft_server: None,
                minecraft_java_server: None,
                minecraft_bedrock_server: None,
            },
        }
    }

    fn assert_project_slug_validation(slug: &str, expected_valid: bool) {
        let result = project_create_with_slug(slug).validate();

        assert_eq!(
            result.is_ok(),
            expected_valid,
            "unexpected validation result for slug `{slug}`"
        );
    }

    #[test]
    fn project_create_accepts_legacy_server_visibility() {
        for (status, expected) in [
            ("approved", ProjectVisibility::Public),
            ("unlisted", ProjectVisibility::Unlisted),
            ("private", ProjectVisibility::Private),
        ] {
            let request: ProjectCreate = serde_json::from_value(serde_json::json!({
                "base": { "name": "test server", "slug": "test-server", "summary": "test summary", "description": "", "requested_status": status },
                "minecraft_server": {},
                "minecraft_java_server": { "address": "" },
                "minecraft_bedrock_server": { "address": "" }
            })).unwrap();
            assert_eq!(
                request.base.requested_status.unwrap().visibility(),
                Some(expected)
            );
        }
    }

    #[test]
    fn project_create_accepts_url_safe_base_slugs() {
        for slug in ["valid-slug", "Valid-Slug", "valid123"] {
            assert_project_slug_validation(slug, true);
        }
    }

    #[test]
    fn project_create_rejects_unsafe_base_slugs() {
        for slug in [
            "invalid_slug",
            "invalid.slug",
            "invalid/slug",
            "../invalid",
            r#"invalid"slug"#,
            "invalid$slug",
            "invalid slug",
            "invalid#slug",
        ] {
            assert_project_slug_validation(slug, false);
        }
    }
}
