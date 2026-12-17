use anyhow::Result;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures::TryStreamExt;
use heck::ToKebabCase;
use itertools::Itertools;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tracing::{info, warn};

use crate::database::PgPool;

use crate::database::models::{
    DBOrganizationId, DBProjectId, DBUserId, DBVersionId,
};
use crate::models::disclosures::ProjectDisclosure;
use crate::models::exp;
use crate::models::ids::{ProjectId, VersionId};
use crate::models::projects::{DependencyType, VersionStatus};
use crate::models::v2::projects::LegacyProject;
use crate::routes::v2_reroute;
use crate::search::{
    SearchDocumentBatch, SearchProjectDependency, UploadSearchProject,
    UploadSearchVersion,
};
use crate::util::error::Context;
use xredis::RedisPool;

struct PartialProject {
    id: DBProjectId,
    name: String,
    summary: String,
    downloads: i32,
    follows: i32,
    icon_url: Option<String>,
    updated: DateTime<Utc>,
    approved: DateTime<Utc>,
    slug: Option<String>,
    color: Option<i32>,
    license: String,
    components: exp::ProjectSerial,
}

pub(crate) fn normalize_for_search(s: &str) -> String {
    static SPECIAL_CHARS_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[^a-zA-Z0-9-.\s]").expect("valid regex"));

    SPECIAL_CHARS_RE.replace_all(s, "").to_kebab_case()
}

struct ProjectOwner {
    username: String,
    user_id: DBUserId,
    org_name: Option<String>,
    org_id: Option<DBOrganizationId>,
}

pub async fn index_local(
    pool: &PgPool,
    redis: &RedisPool,
    cursor: i64,
    limit: i64,
) -> anyhow::Result<(SearchDocumentBatch, i64)> {
    info!("Indexing local projects!");

    let db_projects = sqlx::query!(
		r#"
        SELECT m.id id, m.name name, m.summary summary, m.downloads downloads, m.follows follows,
        m.icon_url icon_url, m.updated updated, m.approved approved, m.published, m.license license, m.slug slug, m.color,
        m.components AS "components: sqlx::types::Json<exp::ProjectSerial>"
        FROM mods m
        WHERE m.visibility = 'public' AND m.review_outcome = 'approved' AND m.id > $2
        GROUP BY m.id
        ORDER BY m.id ASC
        LIMIT $1;
        "#,
        limit,
        cursor,
    )
        .fetch(pool)
        .map_ok(|m| {
            PartialProject {
                id: DBProjectId(m.id),
                name: m.name,
                summary: m.summary,
                downloads: m.downloads,
                follows: m.follows,
                icon_url: m.icon_url,
                updated: m.updated,
                approved: m.approved.unwrap_or(m.published),
                slug: m.slug,
                color: m.color,
                license: m.license,
                components: m.components.0,
            }
        })
        .try_collect::<Vec<PartialProject>>()
        .await
        .context("failed to fetch projects")?;

    let project_ids = db_projects.iter().map(|x| x.id.0).collect::<Vec<i64>>();
    let Some(largest) = project_ids.iter().max() else {
        return Ok((SearchDocumentBatch::default(), i64::MAX));
    };

    let documents =
        build_search_documents(pool, redis, db_projects, None).await?;
    Ok((documents, *largest))
}

pub async fn build_project_documents(
    pool: &PgPool,
    redis: &RedisPool,
    project_ids: &[ProjectId],
) -> anyhow::Result<Vec<UploadSearchProject>> {
    let version_ids = HashSet::new();
    Ok(build_search_document_batch(
        pool,
        redis,
        project_ids,
        Some(&version_ids),
    )
    .await?
    .projects)
}

pub async fn build_project_and_all_version_documents(
    pool: &PgPool,
    redis: &RedisPool,
    project_ids: &[ProjectId],
) -> anyhow::Result<SearchDocumentBatch> {
    build_search_document_batch(pool, redis, project_ids, None).await
}

pub async fn build_version_change_documents(
    pool: &PgPool,
    redis: &RedisPool,
    project_ids: &[ProjectId],
    version_ids: &[VersionId],
) -> anyhow::Result<SearchDocumentBatch> {
    let version_ids = version_ids
        .iter()
        .copied()
        .map(DBVersionId::from)
        .collect::<HashSet<_>>();
    build_search_document_batch(pool, redis, project_ids, Some(&version_ids))
        .await
}

async fn build_search_document_batch(
    pool: &PgPool,
    redis: &RedisPool,
    project_ids: &[ProjectId],
    version_ids: Option<&HashSet<DBVersionId>>,
) -> anyhow::Result<SearchDocumentBatch> {
    let project_ids = project_ids
        .iter()
        .map(|project_id| DBProjectId::from(*project_id).0)
        .collect::<Vec<_>>();

    let db_projects = sqlx::query!(
        r#"
		SELECT m.id id, m.name name, m.summary summary, m.downloads downloads, m.follows follows,
		m.icon_url icon_url, m.updated updated, m.approved approved, m.published, m.license license, m.slug slug, m.color,
		m.components AS "components: sqlx::types::Json<exp::ProjectSerial>"
		FROM mods m
		WHERE m.visibility = 'public' AND m.review_outcome = 'approved' AND m.id = ANY($1)
		GROUP BY m.id
		ORDER BY m.id ASC;
		"#,
        &project_ids,
    )
    .fetch(pool)
    .map_ok(|m| PartialProject {
        id: DBProjectId(m.id),
        name: m.name,
        summary: m.summary,
        downloads: m.downloads,
        follows: m.follows,
        icon_url: m.icon_url,
        updated: m.updated,
        approved: m.approved.unwrap_or(m.published),
        slug: m.slug,
        color: m.color,
        license: m.license,
        components: m.components.0,
    })
    .try_collect::<Vec<PartialProject>>()
    .await
    .context("failed to fetch project")?;

    build_search_documents(pool, redis, db_projects, version_ids).await
}

async fn build_search_documents(
    pool: &PgPool,
    redis: &RedisPool,
    db_projects: Vec<PartialProject>,
    version_ids: Option<&HashSet<DBVersionId>>,
) -> anyhow::Result<SearchDocumentBatch> {
    let project_ids = db_projects.iter().map(|x| x.id.0).collect::<Vec<i64>>();
    let project_components = db_projects
        .iter()
        .map(|project| (ProjectId::from(project.id), &project.components))
        .collect::<Vec<_>>();
    let project_query_context =
        exp::project::fetch_query_context(&project_components, pool, redis)
            .await
            .context("failed to fetch query context")?;

    info!("Indexing local dependencies!");

    let dependencies: DashMap<DBProjectId, Vec<SearchProjectDependency>> =
        sqlx::query!(
            "
            SELECT DISTINCT v.mod_id dependent_project_id,
                d.mod_dependency_id dependency_project_id,
                d.dependency_type dependency_type,
                m.name dependency_name,
                m.slug dependency_slug,
                m.icon_url dependency_icon_url
            FROM versions v
            INNER JOIN dependencies d ON d.dependent_id = v.id
            INNER JOIN mods m ON m.id = d.mod_dependency_id
            WHERE v.mod_id = ANY($1) AND v.status = ANY($2)
                AND d.mod_dependency_id IS NOT NULL
                AND m.visibility = 'public' AND m.review_outcome = 'approved'
            ",
            &project_ids,
            &listed_version_statuses(),
        )
        .fetch(pool)
        .try_fold(
            DashMap::new(),
            |acc: DashMap<DBProjectId, Vec<SearchProjectDependency>>, m| {
                if let Some(dependency_project_id) = m.dependency_project_id {
                    acc.entry(DBProjectId(m.dependent_project_id))
                        .or_default()
                        .push(SearchProjectDependency {
                            project_id: ProjectId::from(DBProjectId(
                                dependency_project_id,
                            ))
                            .to_string(),
                            dependency_type: DependencyType::from_string(
                                &m.dependency_type,
                            ),
                            name: m.dependency_name,
                            slug: m.dependency_slug,
                            icon_url: m.dependency_icon_url,
                        });
                }

                async move { Ok(acc) }
            },
        )
        .await
        .context("failed to fetch project dependencies")?;

    struct PartialGallery {
        url: String,
        featured: bool,
        ordering: i64,
    }

    info!("Indexing local gallery!");

    let mods_gallery: DashMap<DBProjectId, Vec<PartialGallery>> = sqlx::query!(
        "
        SELECT mod_id, image_url, featured, ordering
        FROM mods_gallery
        WHERE mod_id = ANY($1)
        ",
        &*project_ids,
    )
    .fetch(pool)
    .try_fold(
        DashMap::new(),
        |acc: DashMap<DBProjectId, Vec<PartialGallery>>, m| {
            acc.entry(DBProjectId(m.mod_id)).or_default().push(
                PartialGallery {
                    url: m.image_url,
                    featured: m.featured.unwrap_or(false),
                    ordering: m.ordering,
                },
            );
            async move { Ok(acc) }
        },
    )
    .await?;

    info!("Indexing local categories!");

    let categories: DashMap<DBProjectId, Vec<(String, bool)>> = sqlx::query!(
        "
        SELECT mc.joining_mod_id mod_id, c.category name, mc.is_additional is_additional
        FROM mods_categories mc
        INNER JOIN categories c ON mc.joining_category_id = c.id
        WHERE joining_mod_id = ANY($1)
        ",
        &*project_ids,
    )
    .fetch(pool)
    .try_fold(
        DashMap::new(),
        |acc: DashMap<DBProjectId, Vec<(String, bool)>>, m| {
            acc.entry(DBProjectId(m.mod_id))
                .or_default()
                .push((m.name, m.is_additional));
            async move { Ok(acc) }
        },
    )
    .await?;

    info!("Indexing local disclosures!");

    let project_disclosures: DashMap<
        DBProjectId,
        Vec<(String, serde_json::Value)>,
    > = sqlx::query!(
        "
        SELECT project_id, type, metadata
        FROM project_disclosures
        WHERE project_id = ANY($1) AND deleted_at IS NULL
        ",
        &*project_ids,
    )
    .fetch(pool)
    .try_fold(
        DashMap::new(),
        |acc: DashMap<DBProjectId, Vec<(String, serde_json::Value)>>, m| {
            acc.entry(DBProjectId(m.project_id))
                .or_default()
                .push((m.r#type, m.metadata));
            async move { Ok(acc) }
        },
    )
    .await
    .context("failed to fetch project disclosures")?;

    info!("Indexing local versions!");
    let mut versions = load_project_versions(pool, project_ids.clone()).await?;

    info!("Indexing local org owners!");

    let mods_org_owners: DashMap<DBProjectId, ProjectOwner> = sqlx::query!(
        "
        SELECT m.id mod_id, u.username, u.id uid, o.name orgname, o.id oid
        FROM mods m
        INNER JOIN organizations o ON o.id = m.organization_id
        INNER JOIN team_members tm ON tm.is_owner = TRUE and tm.team_id = o.team_id
        INNER JOIN users u ON u.id = tm.user_id
        WHERE m.id = ANY($1)
        ",
        &*project_ids,
    )
    .fetch(pool)
    .try_fold(DashMap::new(), |acc: DashMap<DBProjectId, ProjectOwner>, m| {
        acc.insert(DBProjectId(m.mod_id), ProjectOwner {
			username: m.username,
			user_id: DBUserId(m.uid),
			org_name: Some(m.orgname),
			org_id: Some(DBOrganizationId(m.oid)),
		});
        async move { Ok(acc) }
    })
    .await?;

    info!("Indexing local team owners!");

    let mods_team_owners: DashMap<DBProjectId, ProjectOwner> = sqlx::query!(
        "
        SELECT m.id mod_id, u.username, u.id uid
        FROM mods m
        INNER JOIN team_members tm ON tm.is_owner = TRUE and tm.team_id = m.team_id
        INNER JOIN users u ON u.id = tm.user_id
        WHERE m.id = ANY($1)
        ",
        &project_ids,
    )
    .fetch(pool)
    .try_fold(DashMap::new(), |acc: DashMap<DBProjectId, ProjectOwner>, m| {
        acc.insert(DBProjectId(m.mod_id), ProjectOwner {
			username: m.username,
			user_id: DBUserId(m.uid),
			org_name: None,
			org_id: None,
		});
        async move { Ok(acc) }
    })
    .await?;

    info!("Indexing loaders, project types!");
    let mut project_uploads = Vec::new();
    let mut version_uploads = Vec::new();

    let total_len = db_projects.len();
    let mut count = 0;
    for project in db_projects {
        count += 1;

        if count % 1000 == 0 {
            info!("projects index prog: {count}/{total_len}");
        }
        let Some((
            _,
            ProjectOwner {
                username,
                user_id,
                org_name,
                org_id,
            },
        )) = mods_org_owners
            .remove(&project.id)
            .or_else(|| mods_team_owners.remove(&project.id))
        else {
            warn!(
                "org owner not found for project {} id: {}!",
                project.name, project.id.0
            );
            continue;
        };

        let license = match project.license.split(' ').next() {
            Some(license) => license.to_string(),
            None => project.license.clone(),
        };

        let open_source = match spdx::license_id(&license) {
            Some(id) => id.is_osi_approved(),
            _ => false,
        };

        let (featured_gallery, gallery) =
            if let Some((_, gallery)) = mods_gallery.remove(&project.id) {
                let mut vals = Vec::new();
                let mut featured = None;

                for x in gallery
                    .into_iter()
                    .sorted_by(|a, b| a.ordering.cmp(&b.ordering))
                {
                    if x.featured && featured.is_none() {
                        featured = Some(x.url);
                    } else {
                        vals.push(x.url);
                    }
                }

                (featured, vals)
            } else {
                (None, vec![])
            };

        let (categories, display_categories) =
            if let Some((_, categories)) = categories.remove(&project.id) {
                let mut vals = Vec::new();
                let mut featured_vals = Vec::new();

                for (val, is_additional) in categories {
                    if !is_additional {
                        featured_vals.push(val.clone());
                    }

                    vals.push(val);
                }

                (vals, featured_vals)
            } else {
                (vec![], vec![])
            };
        let mut project_categories = categories;
        project_categories.sort();
        project_categories.dedup();

        let disclosure_types = project_disclosures
            .remove(&project.id)
            .map(|(_, disclosures)| disclosures)
            .unwrap_or_default()
            .into_iter()
            .flat_map(|(kind, metadata): (String, serde_json::Value)| {
                let disclosure =
                    match ProjectDisclosure::from_parts(&kind, metadata) {
                        Ok(disclosure) => disclosure,
                        Err(e) => {
                            warn!(
                                project_id = project.id.0,
                                disclosure_type = kind,
                                "indexing project disclosure without its metadata: {e}"
                            );
                            return vec![kind];
                        }
                    };

                let mut disclosure_type_tokens = vec![kind.clone()];

                match &disclosure {
                    ProjectDisclosure::AiContent { uses, .. } => {
                        disclosure_type_tokens.extend(uses.iter().map(|usage| {
                            format!("{kind}_{}", <&'static str>::from(usage))
                        }));
                    }
                    ProjectDisclosure::Telemetry { consent, .. } => {
                        disclosure_type_tokens.push(format!(
                            "{kind}_{}",
                            <&'static str>::from(consent)
                        ));
                    }
                    _ => {}
                }
                disclosure_type_tokens
            })
            .collect::<Vec<_>>();
        let dependencies = dependencies
            .get(&project.id)
            .map(|x| x.clone())
            .unwrap_or_default();
        let dependency_project_ids = dependencies
            .iter()
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();
        let compatible_dependency_project_ids = dependencies
            .iter()
            .filter(|dependency| {
                matches!(
                    dependency.dependency_type,
                    DependencyType::Required
                        | DependencyType::Optional
                        | DependencyType::Embedded
                )
            })
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();
        let required_dependency_project_ids = dependencies
            .iter()
            .filter(|dependency| {
                dependency.dependency_type == DependencyType::Required
            })
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();
        let optional_dependency_project_ids = dependencies
            .iter()
            .filter(|dependency| {
                dependency.dependency_type == DependencyType::Optional
            })
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();
        let embedded_dependency_project_ids = dependencies
            .iter()
            .filter(|dependency| {
                dependency.dependency_type == DependencyType::Embedded
            })
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();
        let incompatible_dependency_project_ids = dependencies
            .iter()
            .filter(|dependency| {
                dependency.dependency_type == DependencyType::Incompatible
            })
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>();

        let versions = versions.remove(&project.id).unwrap_or_default();
        let latest_version = versions.iter().max_by(|a, b| {
            a.date_published
                .cmp(&b.date_published)
                .then_with(|| a.id.0.cmp(&b.id.0))
        });

        let mut loader_fields =
            minecraft_search_fields(versions.iter().filter_map(|version| {
                version.components.minecraft_mod.as_ref()
            }));
        let project_environment = versions.iter().rev().find_map(|version| {
            version.components.minecraft_mod.as_ref()?.environment
        });
        let project_loader_fields = loader_fields.clone();

        let mut project_loaders = versions
            .iter()
            .flat_map(|x| x.loaders.clone())
            .collect::<Vec<_>>();
        project_loaders.sort();
        project_loaders.dedup();

        let mut project_types = versions
            .iter()
            .flat_map(|x| x.project_types.clone())
            .collect::<Vec<_>>();
        project_types.sort();
        project_types.dedup();
        exp::compat::correct_project_types(
            &project.components,
            &mut project_types,
        );

        let project_id = ProjectId::from(project.id).to_string();
        version_uploads.extend(versions.iter().filter_map(|version| {
            if version_ids
                .is_some_and(|version_ids| !version_ids.contains(&version.id))
            {
                return None;
            }

            let minecraft = version.components.minecraft_mod.as_ref();
            let mut fields = minecraft_search_fields(minecraft.into_iter());
            let mut version_project_types = version.project_types.clone();
            exp::compat::correct_project_types(
                &project.components,
                &mut version_project_types,
            );

            // SPECIAL BEHAVIOUR
            // Todo: revisit.
            // For consistency with v2 searching, we consider the loader field 'mrpack_loaders' to be a category.
            // These were previously considered the loader, and in v2, the loader is a category for searching.
            // So to avoid breakage or awkward conversions, we just consider those loader_fields to be categories.
            // The loaders are kept in the project document's aggregated loader fields as well, so that no information is lost on retrieval.
            let mut version_categories = project_categories.clone();
            version_categories.extend(version.loaders.iter().cloned());
            let mrpack_loaders = fields
                .get("mrpack_loaders")
                .into_iter()
                .flatten()
                .filter_map(|value| value.as_str().map(String::from))
                .collect::<Vec<_>>();
            version_categories.extend(mrpack_loaders);
            if fields.contains_key("mrpack_loaders") {
                version_categories.retain(|category| category != "mrpack");
            }
            version_categories.sort();
            version_categories.dedup();

            let (_, v2_og_project_type) =
                LegacyProject::get_project_type(&version_project_types);
            let (client_side, server_side) =
                v2_reroute::convert_minecraft_environment_to_v2_side_types(
                    minecraft
                        .and_then(|component| component.environment)
                        .unwrap_or(exp::minecraft::Environment::Unknown),
                    Some(&v2_og_project_type),
                );
            fields.insert(
                "client_side".to_owned(),
                vec![serde_json::Value::String(
                    client_side.as_str().to_owned(),
                )],
            );
            fields.insert(
                "server_side".to_owned(),
                vec![serde_json::Value::String(
                    server_side.as_str().to_owned(),
                )],
            );
            fields.insert(
                "file_types".to_owned(),
                search_strings(
                    version
                        .file_types
                        .iter()
                        .map(|file_type| file_type.as_str()),
                ),
            );
            fields.retain(|field, _| {
                matches!(
                    field.as_str(),
                    "environment"
                        | "game_versions"
                        | "client_side"
                        | "server_side"
                        | "file_types"
                )
            });

            Some(UploadSearchVersion {
                version_id: VersionId::from(version.id).to_string(),
                project_id: project_id.clone(),
                categories: version_categories,
                project_types: version_project_types,
                version_published_timestamp: version.date_published.timestamp(),
                loader_fields: fields,
            })
        }));

        let mut categories = project_categories.clone();
        categories.extend(project_loaders.iter().cloned());

        let mrpack_loaders = loader_fields
            .get("mrpack_loaders")
            .into_iter()
            .flatten()
            .filter_map(|value| value.as_str().map(String::from))
            .collect::<Vec<_>>();
        categories.extend(mrpack_loaders);
        if loader_fields.contains_key("mrpack_loaders") {
            categories.retain(|category| category != "mrpack");
        }
        categories.sort();
        categories.dedup();

        let (_, v2_og_project_type) =
            LegacyProject::get_project_type(&project_types);
        let (client_side, server_side) =
            v2_reroute::convert_minecraft_environment_to_v2_side_types(
                project_environment
                    .unwrap_or(exp::minecraft::Environment::Unknown),
                Some(&v2_og_project_type),
            );

        loader_fields.insert(
            "client_side".to_owned(),
            vec![serde_json::Value::String(client_side.as_str().to_owned())],
        );
        loader_fields.insert(
            "server_side".to_owned(),
            vec![serde_json::Value::String(server_side.as_str().to_owned())],
        );

        let components = project
            .components
            .clone()
            .into_query(ProjectId::from(project.id), &project_query_context)
            .context("failed to populate query components")?;
        let indexed_name = normalize_for_search(&project.name);

        project_uploads.push(UploadSearchProject {
            version_id: latest_version.map(|version| {
                crate::models::ids::VersionId::from(version.id).to_string()
            }),
            project_id,
            name: project.name,
            indexed_name,
            summary: project.summary,
            categories,
            project_categories,
            display_categories,
            follows: project.follows,
            downloads: project.downloads,
            log_downloads: (project.downloads.max(1) as f64).ln(),
            icon_url: project.icon_url,
            author: username.clone(),
            author_id: ariadne::ids::UserId::from(user_id).to_string(),
            organization: org_name,
            organization_id: org_id.map(|id| {
                crate::models::ids::OrganizationId::from(id).to_string()
            }),
            indexed_author: normalize_for_search(&username),
            date_created: project.approved,
            created_timestamp: project.approved.timestamp(),
            date_modified: project.updated,
            modified_timestamp: project.updated.timestamp(),
            version_published_timestamp: latest_version
                .map(|version| version.date_published.timestamp()),
            license,
            slug: project.slug,
            project_types: project_types.clone(),
            all_project_types: project_types,
            gallery,
            featured_gallery,
            open_source,
            color: project.color.map(|x| x as u32),
            dependency_project_ids,
            compatible_dependency_project_ids,
            required_dependency_project_ids,
            optional_dependency_project_ids,
            embedded_dependency_project_ids,
            incompatible_dependency_project_ids,
            dependencies,
            disclosure_types,
            project_loader_fields,
            loader_fields,
            loaders: project_loaders,
            components,
        });
    }

    Ok(SearchDocumentBatch {
        projects: project_uploads,
        versions: version_uploads,
    })
}

fn minecraft_search_fields<'a>(
    components: impl Iterator<Item = &'a exp::minecraft::ModVersion>,
) -> HashMap<String, Vec<serde_json::Value>> {
    let mut names = HashSet::new();
    let mut environments = HashSet::new();
    let mut loaders = HashSet::new();
    let mut has_minecraft = false;
    for component in components {
        has_minecraft = true;
        names
            .extend(component.game_versions.iter().map(|name| name.0.as_str()));
        environments.extend(component.environment);
        loaders.extend(component.mrpack_loaders.iter().copied());
    }
    let mut fields = HashMap::new();
    if has_minecraft {
        fields.insert("game_versions".to_owned(), search_strings(names));
        fields.insert(
            "mrpack_loaders".to_owned(),
            search_strings(loaders.iter().map(|loader| loader.as_str())),
        );
    }
    if !environments.is_empty() {
        fields.insert(
            "environment".to_owned(),
            search_strings(
                environments.iter().map(|environment| environment.as_str()),
            ),
        );
    }
    fields
}

fn search_strings<'a>(
    values: impl IntoIterator<Item = &'a str>,
) -> Vec<serde_json::Value> {
    values
        .into_iter()
        .sorted()
        .map(|value| serde_json::Value::String(value.to_owned()))
        .collect()
}

struct PartialVersion {
    id: DBVersionId,
    loaders: Vec<String>,
    project_types: Vec<String>,
    file_types: Vec<String>,
    components: exp::version::VersionSerial,
    date_published: DateTime<Utc>,
}

fn listed_version_statuses() -> Vec<String> {
    VersionStatus::iterator()
        .filter(VersionStatus::is_listed)
        .map(|status| status.to_string())
        .collect()
}

async fn load_project_versions(
    pool: &PgPool,
    project_ids: Vec<i64>,
) -> Result<HashMap<DBProjectId, Vec<PartialVersion>>> {
    let versions: HashMap<
        DBProjectId,
        Vec<(DBVersionId, DateTime<Utc>, exp::version::VersionSerial)>,
    > = sqlx::query!(
        r#"
        SELECT v.id, v.mod_id, v.date_published,
			v.components AS "components!: sqlx::types::Json<exp::version::VersionSerial>"
        FROM versions v
        WHERE mod_id = ANY($1) AND status = ANY($2)
        "#,
        &project_ids,
        &listed_version_statuses(),
    )
    .fetch(pool)
    .try_fold(
        HashMap::new(),
        |mut acc: HashMap<
            DBProjectId,
            Vec<(DBVersionId, DateTime<Utc>, exp::version::VersionSerial)>,
        >,
         m| {
            acc.entry(DBProjectId(m.mod_id)).or_default().push((
                DBVersionId(m.id),
                m.date_published,
                m.components.0,
            ));
            async move { Ok(acc) }
        },
    )
    .await
    .context("failed to fetch versions")?;

    // Get project types, loaders
    #[derive(Default)]
    struct VersionLoaderData {
        loaders: Vec<String>,
        project_types: Vec<String>,
    }

    let all_version_ids = versions
        .values()
        .flat_map(|version_ids| version_ids.iter())
        .map(|(version_id, _, _)| version_id.0)
        .collect::<Vec<i64>>();

    let loaders_ptypes: DashMap<DBVersionId, VersionLoaderData> = sqlx::query!(
        "
        SELECT DISTINCT version_id,
            ARRAY_AGG(DISTINCT l.loader) filter (where l.loader is not null) loaders,
            ARRAY_AGG(DISTINCT pt.name) filter (where pt.name is not null) project_types
        FROM versions v
        INNER JOIN loaders_versions lv ON v.id = lv.version_id
        INNER JOIN loaders l ON lv.loader_id = l.id
        INNER JOIN loaders_project_types lpt ON lpt.joining_loader_id = l.id
        INNER JOIN project_types pt ON pt.id = lpt.joining_project_type_id
        WHERE v.id = ANY($1)
        GROUP BY version_id
        ",
        &all_version_ids
    )
    .fetch(pool)
    .map_ok(|m| {
        let version_id = DBVersionId(m.version_id);

        let version_loader_data = VersionLoaderData {
            loaders: m.loaders.unwrap_or_default(),
            project_types: m.project_types.unwrap_or_default(),
        };
        (version_id, version_loader_data)
    })
    .try_collect()
    .await
    .context("failed to fetch loaders and project types")?;

    let file_types: DashMap<DBVersionId, Vec<String>> = sqlx::query!(
        "
        SELECT DISTINCT version_id, file_type
        FROM files
        WHERE version_id = ANY($1) AND file_type IS NOT NULL
        ",
        &all_version_ids
    )
    .fetch(pool)
    .try_fold(
        DashMap::new(),
        |acc: DashMap<DBVersionId, Vec<String>>, m| {
            if let Some(file_type) = m.file_type {
                acc.entry(DBVersionId(m.version_id))
                    .or_default()
                    .push(file_type);
            }
            async move { Ok(acc) }
        },
    )
    .await
    .context("failed to fetch version file types")?;

    // Convert to partial versions
    let mut res_versions: HashMap<DBProjectId, Vec<PartialVersion>> =
        HashMap::new();
    for (project_id, version_ids) in &versions {
        for (version_id, date_published, components) in version_ids {
            // Extract version-specific data fetched
            // We use 'remove' as every version is only in the map once
            let version_loader_data = loaders_ptypes
                .remove(version_id)
                .map(|(_, version_loader_data)| version_loader_data)
                .unwrap_or_default();
            let version_file_types = file_types
                .remove(version_id)
                .map(|(_, file_types)| file_types)
                .unwrap_or_default();

            res_versions
                .entry(*project_id)
                .or_default()
                .push(PartialVersion {
                    id: *version_id,
                    loaders: version_loader_data.loaders,
                    project_types: version_loader_data.project_types,
                    file_types: version_file_types,
                    components: components.clone(),
                    date_published: *date_published,
                });
        }
    }

    Ok(res_versions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_for_search_removes_special_chars() {
        assert_eq!(normalize_for_search("Xaero's Minimap"), "xaeros-minimap");
        assert_eq!(normalize_for_search("JourneyMap"), "journey-map");
        assert_eq!(normalize_for_search("journey-map"), "journey-map");
        assert_eq!(normalize_for_search("SomeUserName"), "some-user-name");
    }

    #[test]
    fn test_normalize_for_search_handles_whitespace() {
        assert_eq!(
            normalize_for_search("Some  Project  Name"),
            "some-project-name"
        );
        assert_eq!(normalize_for_search("  padded  "), "padded");
    }

    #[test]
    fn test_normalize_for_search_handles_numbers() {
        assert_eq!(normalize_for_search("Project 123"), "project-123");
        assert_eq!(normalize_for_search("Test 1.0"), "test-1-0");
    }
}
