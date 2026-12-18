use crate::routes::v3::projects::mutation::ProjectMutations;
use crate::util::MinecraftMeta;
use crate::util::error::ApiContext as _;
use crate::util::error::Context as _;
use anyhow::anyhow;
use std::collections::HashMap;

use super::ApiError;
use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models;
use crate::models::ids::VersionId;
use crate::models::pats::Scopes;
use crate::models::projects::{
    Dependency, FileType, Version, VersionStatus, VersionType,
};
use crate::models::v2::projects::LegacyVersion;
use crate::queue::session::AuthQueue;
use crate::routes::{v2_reroute, v3};
use crate::search::SearchState;
use actix_web::{HttpRequest, HttpResponse, delete, get, patch, web};
use serde::{Deserialize, Serialize};
use validator::Validate;
use xredis::RedisPool;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(versions_get);
    cfg.service(super::version_creation::version_create);
    cfg.service(
        web::scope("/version")
            .service(version_get)
            .service(version_delete)
            .service(version_edit)
            .service(super::version_creation::upload_file_to_version),
    );
}

#[derive(Serialize, Deserialize, Clone, utoipa::ToSchema)]
pub struct VersionListFilters {
    pub game_versions: Option<String>,
    pub loaders: Option<String>,
    pub featured: Option<bool>,
    pub version_type: Option<VersionType>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    #[serde(default = "default_true")]
    pub include_changelog: bool,
}

impl VersionListFilters {
    fn into_v3(self) -> v3::versions::VersionListFilters {
        let filters = self;
        let loaders = if let Some(loaders) = filters.loaders {
            if let Ok(mut loaders) =
                serde_json::from_str::<Vec<String>>(&loaders)
            {
                loaders.push("mrpack".to_string());
                Some(loaders)
            } else {
                None
            }
        } else {
            None
        };

        let loader_fields = if let Some(game_versions) = filters.game_versions {
            // TODO: extract this logic which is similar to the other v2->v3 version_file functions
            let mut loader_fields = HashMap::new();
            serde_json::from_str::<Vec<String>>(&game_versions)
                .ok()
                .and_then(|versions| {
                    let mut game_versions: Vec<serde_json::Value> = vec![];
                    for gv in versions {
                        game_versions.push(serde_json::json!(gv.clone()));
                    }
                    loader_fields
                        .insert("game_versions".to_string(), game_versions);

                    if let Some(ref loaders) = loaders {
                        loader_fields.insert(
                            "loaders".to_string(),
                            loaders
                                .iter()
                                .map(|x| serde_json::json!(x.clone()))
                                .collect(),
                        );
                    }

                    serde_json::to_string(&loader_fields).ok()
                })
        } else {
            None
        };

        v3::versions::VersionListFilters {
            loader_fields,
            loaders: loaders.and_then(|x| serde_json::to_string(&x).ok()),
            featured: filters.featured,
            version_type: filters.version_type,
            limit: filters.limit,
            offset: filters.offset,
            include_changelog: filters.include_changelog,
        }
    }
}

fn default_true() -> bool {
    true
}

/// List versions for a project.
#[utoipa::path(
	context_path = "/project/{project_id}",
	tag = "versions",
    get,
    operation_id = "getProjectVersions",
    params(
        ("project_id" = String, Path, description = "The ID or slug of the project"),
        ("loaders" = Option<String>, Query, description = "JSON array of loaders to filter by"),
        ("game_versions" = Option<String>, Query, description = "JSON array of game versions to filter by"),
        ("featured" = Option<bool>, Query, description = "Filter by featured status"),
        ("version_type" = Option<VersionType>, Query, description = "Filter by version type"),
        ("limit" = Option<usize>, Query, description = "Maximum number of versions"),
        ("offset" = Option<usize>, Query, description = "Version offset"),
        ("include_changelog" = Option<bool>, Query, description = "Whether to include changelog fields")
    ),
    responses(
        (status = 200, description = "Expected response to a valid request", body = Vec<LegacyVersion>),
        (
            status = 404,
            description = "The requested item(s) were not found or no authorization to access the requested item(s)"
        )
    )
)]
#[get("/version")]
pub async fn version_list(
    minecraft_meta: web::Data<MinecraftMeta>,
    req: HttpRequest,
    info: web::Path<(String,)>,
    web::Query(filters): web::Query<VersionListFilters>,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    if let Some(response) = crate::routes::redirect_ref(
        &req,
        "project_id",
        pool.as_ref(),
        redis.as_ref(),
        session_queue.as_ref(),
        Scopes::PROJECT_READ | Scopes::VERSION_READ,
    )
    .await?
    {
        return Ok(response);
    }

    let filters = filters.into_v3();

    let response = v3::versions::version_list_internal(
        minecraft_meta.clone(),
        req,
        info,
        web::Query(filters),
        pool,
        ro_pool,
        redis,
        session_queue,
    )
    .await
    .or_else(v2_reroute::flatten_404_error)
    .api_context("flattening v2 not-found response")?;

    // Convert response to V2 format
    match v2_reroute::extract_ok_json::<Vec<Version>>(response).await {
        Ok(versions) => {
            let v2_versions = versions
                .into_iter()
                .map(LegacyVersion::from)
                .collect::<Vec<_>>();
            Ok(HttpResponse::Ok().json(v2_versions))
        }
        Err(response) => Ok(response),
    }
}

// Given a project ID/slug and a version slug
/// Get a project version by ID or version number.
#[utoipa::path(
	context_path = "/project/{project_id}",
	tag = "versions",
    get,
    operation_id = "getVersionFromIdOrNumber",
    params(
        ("project_id" = String, Path, description = "The ID or slug of the project"),
        ("slug" = String, Path, description = "The version ID or version number")
    ),
    responses(
        (status = 200, description = "Expected response to a valid request", body = LegacyVersion),
        (
            status = 404,
            description = "The requested item(s) were not found or no authorization to access the requested item(s)"
        )
    )
)]
#[get("/version/{slug}")]
pub async fn version_project_get(
    req: HttpRequest,
    info: web::Path<(String, String)>,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    if let Some(response) = crate::routes::redirect_ref(
        &req,
        "project_id",
        pool.as_ref(),
        redis.as_ref(),
        session_queue.as_ref(),
        Scopes::PROJECT_READ | Scopes::VERSION_READ,
    )
    .await?
    {
        return Ok(response);
    }

    let id = info.into_inner();
    let response = v3::versions::version_project_get_helper(
        req,
        id,
        pool,
        ro_pool,
        redis,
        session_queue,
    )
    .await
    .or_else(v2_reroute::flatten_404_error)
    .api_context("flattening v2 not-found response")?;
    // Convert response to V2 format
    match v2_reroute::extract_ok_json::<Version>(response).await {
        Ok(version) => {
            let v2_version = LegacyVersion::from(version);
            Ok(HttpResponse::Ok().json(v2_version))
        }
        Err(response) => Ok(response),
    }
}

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
pub struct VersionsFilters {
    pub ids: Option<String>,
    pub project_ids: Option<String>,
    pub game_versions: Option<String>,
    pub loaders: Option<String>,
    pub featured: Option<String>,
    pub version_type: Option<String>,
    pub limit: Option<String>,
    pub offset: Option<String>,
    #[serde(default = "default_true")]
    pub include_changelog: bool,
}

/// Get multiple versions by ID, or list versions across projects.
#[utoipa::path(
	tag = "versions",
    get,
    operation_id = "getVersions",
    params(
		("ids" = Option<String>, Query, description = "JSON array of version IDs; exactly one of ids and project_ids is required. Listing filters are ignored for ids"),
		("project_ids" = Option<String>, Query, description = "JSON array of at most 100 project IDs or slugs; missing or inaccessible projects are omitted"),
		("game_versions" = Option<String>, Query, description = "JSON array of game versions to filter project listings by"),
		("loaders" = Option<String>, Query, description = "JSON array of loaders to filter project listings by"),
		("featured" = Option<bool>, Query, description = "Featured filter with per-project automatic featured fallback"),
		("version_type" = Option<VersionType>, Query, description = "Filter project listings by version type"),
		("limit" = Option<usize>, Query, description = "Global maximum after filtering and visibility; omitted means no limit. Only for project_ids"),
		("offset" = Option<usize>, Query, description = "Global offset in newest-first order after filtering and visibility. Only for project_ids"),
        ("include_changelog" = Option<bool>, Query, description = "Whether to include changelog fields")
    ),
	responses((status = 200, description = "Expected response to a valid request", body = Vec<LegacyVersion>), (status = 400, description = "Missing or mutually exclusive selectors, more than 100 projects, or invalid parameters"))
)]
#[get("/versions")]
pub async fn versions_get(
    minecraft_meta: web::Data<MinecraftMeta>,
    req: HttpRequest,
    web::Query(query): web::Query<VersionsFilters>,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let ids = match (query.ids, query.project_ids) {
        (Some(ids), None) => v3::versions::VersionIds {
            ids,
            include_changelog: query.include_changelog,
        },
        (None, Some(project_ids)) => {
            let filters = VersionListFilters {
                game_versions: query.game_versions,
                loaders: query.loaders,
                featured: query
                    .featured
                    .map(|value| value.parse::<bool>())
                    .transpose()
                    .request_context("deserializing `featured`")?,
                version_type: query
                    .version_type
                    .map(|value| match value.as_str() {
                        "release" => {
                            Ok(crate::models::projects::VersionType::Release)
                        }
                        "beta" => {
                            Ok(crate::models::projects::VersionType::Beta)
                        }
                        "alpha" => {
                            Ok(crate::models::projects::VersionType::Alpha)
                        }
                        _ => Err(anyhow!("invalid version type `{value}`")),
                    })
                    .transpose()
                    .request_context("deserializing `version_type`")?,
                limit: query
                    .limit
                    .map(|value| value.parse::<usize>())
                    .transpose()
                    .request_context("deserializing `limit`")?,
                offset: query
                    .offset
                    .map(|value| value.parse::<usize>())
                    .transpose()
                    .request_context("deserializing `offset`")?,
                include_changelog: query.include_changelog,
            };
            let project_ids = serde_json::from_str::<Vec<String>>(&project_ids)
                .request_context("deserializing `project_ids`")?;
            if project_ids.len() > 100 {
                return Err(ApiError::Request(anyhow!(
                    "`project_ids` must contain at most 100 projects"
                )));
            }
            for (name, value) in [
                ("game_versions", &filters.game_versions),
                ("loaders", &filters.loaders),
            ] {
                if let Some(value) = value {
                    serde_json::from_str::<Vec<String>>(value)
                        .request_context_with(|| {
                            format!("deserializing `{name}`")
                        })?;
                }
            }
            let requested_loaders = filters
                .loaders
                .as_deref()
                .map(serde_json::from_str::<Vec<String>>)
                .transpose()
                .request_context("deserializing `loaders`")?;
            let user_option = crate::auth::get_user_from_headers(
                &req,
                &**pool,
                &redis,
                &session_queue,
                Scopes::PROJECT_READ | Scopes::VERSION_READ,
            )
            .await
            .ok();
            let mut projects = crate::database::models::DBProject::get_many(
                &project_ids,
                &***ro_pool,
                &redis,
            )
            .await
            .internal_context("fetching projects from database")?;
            let visible = crate::auth::checks::filter_visible_project_ids(
                projects.iter().map(|p| &p.inner).collect(),
                &user_option,
                &pool,
                false,
            )
            .await
            .api_context("filtering visible projects")?;
            projects.retain(|p| visible.contains(&p.inner.id));
            let project_ids = projects
                .iter()
                .map(|project| project.inner.id.0)
                .collect::<Vec<_>>();
            let version_ids = sqlx::query!(
                r#"SELECT id FROM versions WHERE mod_id = ANY($1::bigint[]) ORDER BY id"#,
                &project_ids
            )
            .fetch_all(&***ro_pool)
            .await
            .internal_context("fetching project version ids from database")?
            .into_iter()
            .map(|version| crate::database::models::ids::DBVersionId(version.id))
            .collect::<Vec<_>>();
            let versions = crate::database::models::DBVersion::get_many(
                &version_ids,
                &***ro_pool,
                &redis,
            )
            .await
            .internal_context("fetching versions from database")?;
            let mut grouped = HashMap::new();
            for version in versions {
                if let Some(loaders) = &requested_loaders {
                    let legacy_loaders = if version
                        .loaders
                        .iter()
                        .any(|loader| loader == "mrpack")
                    {
                        version
                            .components
                            .minecraft_mod
                            .as_ref()
                            .map(|component| {
                                component
                                    .mrpack_loaders
                                    .iter()
                                    .map(|loader| loader.as_str().to_owned())
                                    .collect()
                            })
                            .unwrap_or_else(|| version.loaders.clone())
                    } else {
                        version.loaders.clone()
                    };
                    if !legacy_loaders
                        .iter()
                        .any(|loader| loaders.contains(loader))
                    {
                        continue;
                    }
                }
                grouped
                    .entry(version.inner.project_id)
                    .or_insert_with(Vec::new)
                    .push(version);
            }
            let mut filters = filters.into_v3();
            let limit = filters.limit.take();
            let offset = filters.offset.take();
            let auto_featured: Option<Vec<(String, String)>> =
                if filters.featured == Some(true) {
                    Some(
                        v3::versions::auto_featured_filters(
                            minecraft_meta.clone(),
                            &ro_pool,
                            &redis,
                        )
                        .await?,
                    )
                } else {
                    None
                };
            let mut response = Vec::new();
            for mut versions in grouped.into_values() {
                versions.sort_by_key(|version| version.inner.id.0);
                response.extend(
                    v3::versions::filter_project_versions(
                        minecraft_meta.clone(),
                        versions,
                        &filters,
                        &ro_pool,
                        &redis,
                        auto_featured.as_deref(),
                    )
                    .await?,
                );
            }
            let mut response = crate::auth::checks::filter_visible_versions(
                response,
                &user_option,
                &ro_pool,
                &redis,
            )
            .await
            .api_context("filtering visible versions")?;
            response.sort_by(|a, b| {
                b.date_published
                    .cmp(&a.date_published)
                    .then_with(|| a.id.0.cmp(&b.id.0))
            });
            let response = response
                .into_iter()
                .map(|mut version| {
                    if !filters.include_changelog {
                        version.changelog = None;
                    }
                    LegacyVersion::from(version)
                })
                .skip(offset.unwrap_or(0))
                .take(limit.unwrap_or(usize::MAX))
                .collect::<Vec<_>>();
            return Ok(HttpResponse::Ok().json(response));
        }
        _ => {
            return Err(ApiError::Request(anyhow!(
                "exactly one of `ids` and `project_ids` is required"
            )));
        }
    };
    let response = v3::versions::versions_get(
        req,
        web::Query(ids),
        pool,
        ro_pool,
        redis,
        session_queue,
    )
    .await
    .or_else(v2_reroute::flatten_404_error)
    .api_context("flattening v2 not-found response")?;

    // Convert response to V2 format
    match v2_reroute::extract_ok_json::<Vec<Version>>(response).await {
        Ok(versions) => {
            let v2_versions = versions
                .into_iter()
                .map(LegacyVersion::from)
                .collect::<Vec<_>>();
            Ok(HttpResponse::Ok().json(v2_versions))
        }
        Err(response) => Ok(response),
    }
}

/// Get a version by ID.
#[utoipa::path(
	context_path = "/version",
	tag = "versions",
    get,
    operation_id = "getVersion",
    params(
        ("version_id" = models::ids::VersionId, Path, description = "The ID of the version")
    ),
    responses(
        (status = 200, description = "Expected response to a valid request", body = LegacyVersion),
        (
            status = 404,
            description = "The requested item(s) were not found or no authorization to access the requested item(s)"
        )
    )
)]
#[get("/{version_id}")]
pub async fn version_get(
    req: HttpRequest,
    info: web::Path<(models::ids::VersionId,)>,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let id = info.into_inner().0;
    let response = v3::versions::version_get_helper(
        req,
        id,
        pool,
        ro_pool,
        redis,
        session_queue,
    )
    .await
    .map(|b| HttpResponse::Ok().json(b))
    .or_else(v2_reroute::flatten_404_error)
    .api_context("flattening v2 not-found response")?;
    // Convert response to V2 format
    match v2_reroute::extract_ok_json::<Version>(response).await {
        Ok(version) => {
            let v2_version = LegacyVersion::from(version);
            Ok(HttpResponse::Ok().json(v2_version))
        }
        Err(response) => Ok(response),
    }
}

#[derive(Serialize, Deserialize, Validate, utoipa::ToSchema)]
pub struct EditVersion {
    #[validate(
        length(min = 1, max = 64),
        custom(function = "crate::util::validate::validate_name")
    )]
    pub name: Option<String>,
    #[validate(
        length(min = 1, max = 32),
        regex(path = *crate::util::validate::RE_URL_SAFE_RELAXED)
    )]
    pub version_number: Option<String>,
    #[validate(length(max = 65536))]
    pub changelog: Option<String>,
    pub version_type: Option<models::projects::VersionType>,
    #[validate(
        length(min = 0, max = 4096),
        custom(function = "crate::util::validate::validate_deps")
    )]
    pub dependencies: Option<Vec<Dependency>>,
    #[schema(value_type = Option<Vec<String>>)]
    pub game_versions:
        Option<Vec<minecraft_meta_model::model::MinecraftVersionName>>,
    pub loaders: Option<Vec<models::projects::Loader>>,
    pub featured: Option<bool>,
    pub downloads: Option<u32>,
    pub status: Option<VersionStatus>,
    pub file_types: Option<Vec<EditVersionFileType>>,
}

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
pub struct EditVersionFileType {
    pub algorithm: String,
    pub hash: String,
    pub file_type: Option<FileType>,
}

/// Update an existing version.
#[utoipa::path(
	context_path = "/version",
	tag = "versions",
    patch,
    operation_id = "modifyVersion",
    params(
        ("id" = VersionId, Path, description = "The ID of the version")
    ),
    request_body = EditVersion,
    responses(
        (status = NO_CONTENT, description = "Expected response to a valid request"),
        (
            status = 401,
            description = "Incorrect token scopes or no authorization to access the requested item(s)"
        ),
        (
            status = 404,
            description = "The requested item(s) were not found or no authorization to access the requested item(s)"
        )
    ),
    security(("bearer_auth" = ["VERSION_WRITE"]))
)]
#[patch("/{id}")]
pub async fn version_edit(
    minecraft_meta: web::Data<MinecraftMeta>,
    req: HttpRequest,
    info: web::Path<(VersionId,)>,
    pool: web::Data<PgPool>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    new_version: web::Json<EditVersion>,
    session_queue: web::Data<AuthQueue>,
    search_state: web::Data<SearchState>,
    mutations: web::Data<ProjectMutations>,
) -> Result<HttpResponse, ApiError> {
    let mut new_version = new_version.into_inner();
    if let Some(dependencies) = &mut new_version.dependencies {
        let dependency_project_refs = dependencies
            .iter()
            .filter_map(|dependency| dependency.project_id)
            .map(|project_id| project_id.to_string())
            .collect::<Vec<_>>();
        let resolved_dependency_project_ids = crate::routes::resolve_refs(
            &dependency_project_refs,
            pool.as_ref(),
            redis.as_ref(),
        )
        .await?;
        for (dependency, resolved_project_id) in dependencies
            .iter_mut()
            .filter(|dependency| dependency.project_id.is_some())
            .zip(resolved_dependency_project_ids)
        {
            if let Some(project_id) = resolved_project_id {
                dependency.project_id = Some(project_id);
            }
        }
    }

    // Get the older version to get info from
    let old_version = match v3::versions::version_get_helper(
        req.clone(),
        (*info).0,
        pool.clone(),
        ro_pool.clone(),
        redis.clone(),
        session_queue.clone(),
    )
    .await
    {
        Ok(resp) => resp,
        Err(ApiError::NotFound(_)) => {
            return Ok(HttpResponse::NotFound().body(""));
        }
        Err(err) => return Err(err),
    };
    let old_version = match v2_reroute::extract_ok_json::<Version>(
        HttpResponse::Ok().json(old_version.0),
    )
    .await
    {
        Ok(version) => version,
        Err(response) => return Ok(response),
    };

    let mut component = crate::models::exp::minecraft::ModVersionEdit {
        game_versions: new_version.game_versions,
        environment: None,
        mrpack_loaders: None,
    };
    let mut loaders = new_version.loaders;
    if old_version
        .loaders
        .iter()
        .any(|loader| loader.0 == "mrpack")
        && let Some(values) = loaders.take()
    {
        component.mrpack_loaders = Some(
            super::version_creation::parse_mrpack_loaders(&values)
                .request_context("parsing mrpack loaders")?,
        );
    }

    let new_version = v3::versions::EditVersion {
        name: new_version.name,
        version_number: new_version.version_number,
        changelog: new_version.changelog,
        version_type: new_version.version_type,
        dependencies: new_version.dependencies,
        loaders,
        featured: new_version.featured,
        downloads: new_version.downloads,
        status: new_version.status,
        file_types: new_version.file_types.map(|v| {
            v.into_iter()
                .map(|evft| v3::versions::EditVersionFileType {
                    algorithm: evft.algorithm,
                    hash: evft.hash,
                    file_type: evft.file_type,
                })
                .collect::<Vec<_>>()
        }),
        ordering: None,
        minecraft_mod: Some(component),
        fields: HashMap::new(),
    };

    let response = v3::versions::version_edit_helper(
        minecraft_meta.clone(),
        req,
        info.into_inner(),
        pool,
        redis,
        new_version,
        session_queue,
        search_state,
        &mutations,
    )
    .await
    .or_else(v2_reroute::flatten_404_error)
    .api_context("editing version through v3 route")?;
    Ok(response)
}

/// Delete a version by ID.
#[utoipa::path(
	context_path = "/version",
	tag = "versions",
    delete,
    operation_id = "deleteVersion",
    params(
        ("version_id" = VersionId, Path, description = "The ID of the version")
    ),
    responses(
        (status = NO_CONTENT, description = "Expected response to a valid request"),
        (
            status = 401,
            description = "Incorrect token scopes or no authorization to access the requested item(s)"
        ),
        (
            status = 404,
            description = "The requested item(s) were not found or no authorization to access the requested item(s)"
        )
    ),
    security(("bearer_auth" = ["VERSION_DELETE"]))
)]
#[delete("/{version_id}")]
pub async fn version_delete(
    req: HttpRequest,
    info: web::Path<(VersionId,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    search_state: web::Data<SearchState>,
    mutations: web::Data<ProjectMutations>,
) -> Result<HttpResponse, ApiError> {
    // Returns NoContent, so we don't need to convert the response
    v3::versions::version_delete(
        req,
        info,
        pool,
        redis,
        session_queue,
        search_state,
        &mutations,
    )
    .await
    .or_else(v2_reroute::flatten_404_error)
}
