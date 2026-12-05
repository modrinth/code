use crate::ErrorKind;
use crate::state::instances::{
    ContentRequirement, ContentSourceKind, Instance, InstanceFile,
    adapters::sqlite::{content_rows, instance_rows},
};
use crate::state::{
    CacheBehaviour, CachedEntry, Dependency, DependencyType, DirectoryInfo,
    ModLoader, ProjectType, ReleaseChannel, State, Version,
};
use crate::util::fetch::{self, DownloadMeta, DownloadReason};
use crate::util::io;
use anyhow::bail;
use async_trait::async_trait;
use bytes::Bytes;
use modrinth_content_management::{
    ContentMetadataProvider, ContentType, Error as ResolveError,
    ResolutionPreferences, ResolveContentPlan, ResolveContentRequest,
    ResolvedContent,
};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

use super::content_mutation::{
    ContentOrigin, InstallContent, install_stored_file,
};

pub(crate) struct ContentScope {
    pub instance: Instance,
    pub content_set_id: String,
}

pub(crate) struct InstalledContentFile {
    pub relative_path: String,
    pub project_id: Option<String>,
    pub enabled: bool,
}

pub(crate) struct DownloadedProjectVersion {
    pub file_name: String,
    pub file: fetch::DownloadedFile,
    pub project_type: ProjectType,
    pub project_id: String,
    pub version_id: String,
}

pub(crate) struct InstanceInstallProjectRequest {
    pub project_id: String,
    pub version_id: Option<String>,
    pub content_type: ContentType,
    pub selected: ResolutionPreferences,
}

struct CachedEntryContentProvider<'a> {
    state: &'a State,
    cache_behaviour: Option<CacheBehaviour>,
}

#[async_trait]
impl ContentMetadataProvider for CachedEntryContentProvider<'_> {
    async fn get_version(
        &mut self,
        version_id: &str,
    ) -> Result<Option<modrinth_content_management::Version>, ResolveError>
    {
        let version = CachedEntry::get_version(
            version_id,
            self.cache_behaviour,
            &self.state.pool,
            &self.state.api_semaphore,
        )
        .await
        .map_err(resolve_provider_error)?;

        Ok(version.map(version_to_resolver))
    }

    async fn get_project_versions(
        &mut self,
        project_id: &str,
    ) -> Result<Vec<modrinth_content_management::Version>, ResolveError> {
        let versions = CachedEntry::get_project_versions(
            project_id,
            self.cache_behaviour,
            &self.state.pool,
            &self.state.api_semaphore,
        )
        .await
        .map_err(resolve_provider_error)?;

        Ok(versions
            .unwrap_or_default()
            .into_iter()
            .map(version_to_resolver)
            .collect())
    }
}

fn resolve_provider_error(error: crate::Error) -> ResolveError {
    ResolveError::Provider(error.to_string())
}

fn resolver_error(error: ResolveError) -> crate::Error {
    crate::ErrorKind::InputError(error.to_string()).into()
}

fn version_to_resolver(
    version: Version,
) -> modrinth_content_management::Version {
    modrinth_content_management::Version {
        id: version.id,
        project_id: version.project_id,
        date_published: version.date_published,
        version_type: release_channel_to_resolver(
            ReleaseChannel::from_version_type(&version.version_type),
        ),
        dependencies: version
            .dependencies
            .into_iter()
            .map(dependency_to_resolver)
            .collect(),
        game_versions: version.game_versions,
        loaders: version.loaders,
    }
}

fn release_channel_to_resolver(
    channel: ReleaseChannel,
) -> modrinth_content_management::VersionType {
    match channel {
        ReleaseChannel::Release => {
            modrinth_content_management::VersionType::Release
        }
        ReleaseChannel::Beta => modrinth_content_management::VersionType::Beta,
        ReleaseChannel::Alpha => {
            modrinth_content_management::VersionType::Alpha
        }
    }
}

fn dependency_to_resolver(
    dependency: Dependency,
) -> modrinth_content_management::Dependency {
    modrinth_content_management::Dependency {
        version_id: dependency.version_id,
        project_id: dependency.project_id,
        file_name: dependency.file_name,
        dependency_type: match dependency.dependency_type {
            DependencyType::Required => {
                modrinth_content_management::DependencyType::Required
            }
            DependencyType::Optional => {
                modrinth_content_management::DependencyType::Optional
            }
            DependencyType::Incompatible => {
                modrinth_content_management::DependencyType::Incompatible
            }
            DependencyType::Embedded => {
                modrinth_content_management::DependencyType::Embedded
            }
        },
    }
}

fn target_preferences(
    game_version: String,
    loader: ModLoader,
    content_type: ContentType,
) -> ResolutionPreferences {
    let loader = match content_type {
        ContentType::DataPack => "datapack".to_string(),
        ContentType::ResourcePack => "minecraft".to_string(),
        ContentType::Shader => "iris".to_string(),
        _ => loader.as_str().to_string(),
    };

    ResolutionPreferences {
        game_versions: vec![game_version],
        loaders: vec![loader],
    }
}

pub(crate) async fn resolve_install_plan(
    instance_id: &str,
    request: InstanceInstallProjectRequest,
    state: &State,
) -> crate::Result<ResolveContentPlan> {
    let instance = instance_rows::get_instance_by_id(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let content_set =
        content_rows::get_applied_content_set(instance_id, &state.pool)
            .await?
            .ok_or(ErrorKind::InputError(format!(
                "instance {instance_id} has no applied content set"
            )))?;
    let existing_project_ids =
        crate::state::get_installed_project_ids_for_instance(
            instance_id,
            None,
            state,
        )
        .await?;
    let provider = CachedEntryContentProvider {
        state,
        cache_behaviour: Some(CacheBehaviour::MustRevalidate),
    };
    let content_type = request.content_type;
    let pinned_dependency_target = (content_set.loader == ModLoader::Vanilla)
        .then(|| {
            target_preferences(
                content_set.game_version.clone(),
                content_set.loader,
                ContentType::Mod,
            )
        });
    let request = ResolveContentRequest {
        project_id: request.project_id,
        version_id: request.version_id,
        content_type,
        selected: request.selected,
        target: target_preferences(
            content_set.game_version,
            content_set.loader,
            content_type,
        ),
        existing_project_ids,
        update_channel: Some(release_channel_to_resolver(
            instance.update_channel,
        )),
    };

    modrinth_content_management::install::resolve_content_with_pinned_dependency_target(
        provider,
        request,
        pinned_dependency_target.as_ref(),
    )
    .await
    .map_err(resolver_error)
}

pub(crate) async fn install_resolved_content_plan(
    instance_id: &str,
    plan: &ResolveContentPlan,
    state: &State,
) -> crate::Result<Vec<String>> {
    let mut paths = vec![
        add_resolved_content(
            instance_id,
            &plan.primary,
            DownloadReason::Standalone,
            state,
        )
        .await?,
    ];
    for dependency in &plan.dependencies {
        paths.push(
            add_resolved_content(
                instance_id,
                dependency,
                DownloadReason::Dependency,
                state,
            )
            .await?,
        );
    }

    Ok(paths)
}

pub(crate) async fn switch_project_version_with_dependencies(
    instance_id: &str,
    project_path: &str,
    version_id: &str,
    state: &State,
) -> crate::Result<String> {
    let version = CachedEntry::get_version(
        version_id,
        Some(CacheBehaviour::MustRevalidate),
        &state.pool,
        &state.api_semaphore,
    )
    .await?
    .ok_or(ErrorKind::InputError(format!(
        "unable to install version id {version_id}, not found"
    )))?;
    let primary_file_name = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .map(|file| file.filename.as_str())
        .unwrap_or_default();
    let content_type = ProjectType::get_from_version_file(
        version.loaders.clone(),
        primary_file_name,
    )
    .map(ContentType::from)
    .unwrap_or(ContentType::Mod);
    let plan = resolve_install_plan(
        instance_id,
        InstanceInstallProjectRequest {
            project_id: version.project_id,
            version_id: Some(version_id.to_string()),
            content_type,
            selected: ResolutionPreferences::default(),
        },
        state,
    )
    .await?;

    let downloaded = download_project_version(
        instance_id,
        &plan.primary.version_id,
        DownloadReason::Update,
        None,
        state,
    )
    .await?;
    let new_path = add_downloaded_project_version_with_enabled(
        instance_id,
        downloaded,
        ContentSourceKind::Local,
        None,
        Some(project_path),
        state,
    )
    .await?;

    for dependency in &plan.dependencies {
        add_resolved_content(
            instance_id,
            dependency,
            DownloadReason::Dependency,
            state,
        )
        .await?;
    }

    if new_path != project_path {
        rename_project_companion_file(
            instance_id,
            project_path,
            &new_path,
            state,
        )
        .await?;
    }

    Ok(new_path)
}

async fn add_resolved_content(
    instance_id: &str,
    content: &ResolvedContent,
    reason: DownloadReason,
    state: &State,
) -> crate::Result<String> {
    add_project_from_version(
        instance_id,
        &content.version_id,
        reason,
        content.dependent_on_version_id.clone(),
        ContentSourceKind::Local,
        state,
    )
    .await
}

pub(crate) async fn resolve_content_scope(
    instance_id: &str,
    content_set_id: Option<&str>,
    pool: &SqlitePool,
) -> crate::Result<ContentScope> {
    let instance = instance_rows::get_instance_by_id(instance_id, pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let content_set_id = match content_set_id {
        Some(id) => id.to_string(),
        None => instance.applied_content_set_id.clone().ok_or(
            ErrorKind::InputError(format!(
                "instance {} has no applied content set",
                instance.id
            )),
        )?,
    };

    Ok(ContentScope {
        instance,
        content_set_id,
    })
}

pub(crate) async fn add_project_from_version(
    instance_id: &str,
    version_id: &str,
    reason: DownloadReason,
    dependent_on_version_id: Option<String>,
    source_kind: ContentSourceKind,
    state: &State,
) -> crate::Result<String> {
    let downloaded = download_project_version(
        instance_id,
        version_id,
        reason,
        dependent_on_version_id,
        state,
    )
    .await?;

    add_downloaded_project_version(instance_id, downloaded, source_kind, state)
        .await
}

pub(crate) async fn download_project_version(
    instance_id: &str,
    version_id: &str,
    reason: DownloadReason,
    dependent_on_version_id: Option<String>,
    state: &State,
) -> crate::Result<DownloadedProjectVersion> {
    download_project_version_with_progress(
        instance_id,
        version_id,
        reason,
        dependent_on_version_id,
        state,
        None,
    )
    .await
}

pub(crate) async fn download_project_version_with_progress(
    instance_id: &str,
    version_id: &str,
    reason: DownloadReason,
    dependent_on_version_id: Option<String>,
    state: &State,
    progress: Option<&mut fetch::FetchProgressFn<'_>>,
) -> crate::Result<DownloadedProjectVersion> {
    let scope = resolve_content_scope(instance_id, None, &state.pool).await?;
    let content_set =
        content_rows::get_content_set(&scope.content_set_id, &state.pool)
            .await?
            .ok_or(ErrorKind::InputError(format!(
                "unknown content set {}",
                scope.content_set_id
            )))?;
    let version = CachedEntry::get_version(
        version_id,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?
    .ok_or(ErrorKind::InputError(format!(
        "unable to install version id {version_id}, not found"
    )))?;
    let file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .ok_or(ErrorKind::InputError(
            "no files for input version present".to_string(),
        ))?;
    let download_meta = DownloadMeta {
        reason,
        game_version: content_set.game_version,
        loader: content_set.loader.as_str().to_string(),
        dependent_on: dependent_on_version_id,
    };
    let downloaded_file = fetch::fetch_content_file(
        state,
        &[&file.url],
        file.hashes.get("sha512").map(String::as_str),
        Some(u64::from(file.size)),
        Some(&download_meta),
        progress,
    )
    .await?;
    let project_type = ProjectType::get_from_version_file(
        version.loaders.clone(),
        &file.filename,
    )
    .ok_or(ErrorKind::InputError(format!(
        "unable to infer project type for version {version_id}"
    )))?;
    let project_id = version.project_id.clone();
    let version_id = version.id.clone();

    Ok(DownloadedProjectVersion {
        file_name: file.filename.clone(),
        file: downloaded_file,
        project_type,
        project_id,
        version_id,
    })
}

pub(crate) async fn add_downloaded_project_version(
    instance_id: &str,
    downloaded: DownloadedProjectVersion,
    source_kind: ContentSourceKind,
    state: &State,
) -> crate::Result<String> {
    add_downloaded_project_version_with_enabled(
        instance_id,
        downloaded,
        source_kind,
        None,
        None,
        state,
    )
    .await
}

pub(crate) async fn add_downloaded_project_version_with_enabled(
    instance_id: &str,
    downloaded: DownloadedProjectVersion,
    source_kind: ContentSourceKind,
    enabled: Option<bool>,
    replace_path: Option<&str>,
    state: &State,
) -> crate::Result<String> {
    if !path_util::is_safe_file_name(&downloaded.file_name) {
        bail!(ErrorKind::InputError(
            "invalid project filename".to_string()
        ));
    }
    let stored_file = downloaded.file.store_file(&state.content_store).await?;
    let folder =
        install_content_folder(instance_id, downloaded.project_type, state)
            .await?;
    install_stored_file(
        instance_id,
        InstallContent {
            requested_path: &format!("{folder}/{}", downloaded.file_name),
            stored_file: &stored_file,
            project_type: downloaded.project_type,
            source_kind,
            origin: Some(ContentOrigin {
                project_id: &downloaded.project_id,
                version_id: &downloaded.version_id,
            }),
            enabled_override: enabled,
            previous_path: replace_path,
        },
        state,
    )
    .await
}

pub(crate) async fn add_project_from_path(
    instance_id: &str,
    path: &Path,
    project_type: Option<ProjectType>,
    state: &State,
) -> crate::Result<String> {
    let file_name = path.file_name().and_then(|name| name.to_str()).ok_or(
        ErrorKind::InputError("invalid project filename".to_string()),
    )?;
    if !path_util::is_safe_file_name(file_name) {
        bail!(ErrorKind::InputError(
            "invalid project filename".to_string()
        ));
    }
    let project_type = match project_type {
        Some(project_type) => project_type,
        None => {
            super::embedded_content_metadata::infer_project_type_path(path)
                .await?
        }
    };
    let stored_file = state.content_store.import_file(path, state).await?;
    let folder =
        install_content_folder(instance_id, project_type, state).await?;
    install_stored_file(
        instance_id,
        InstallContent {
            requested_path: &format!("{folder}/{file_name}"),
            stored_file: &stored_file,
            project_type,
            source_kind: ContentSourceKind::Local,
            origin: None,
            enabled_override: None,
            previous_path: None,
        },
        state,
    )
    .await
}

pub(crate) async fn add_project_bytes(
    instance_id: &str,
    file_name: &str,
    bytes: Bytes,
    hash: Option<&str>,
    project_type: Option<ProjectType>,
    source_kind: ContentSourceKind,
    project_id: Option<&str>,
    version_id: Option<&str>,
    state: &State,
) -> crate::Result<String> {
    if !path_util::is_safe_file_name(file_name) {
        bail!(ErrorKind::InputError(
            "invalid project filename".to_string()
        ));
    }
    let project_type = match project_type {
        Some(project_type) => project_type,
        None => {
            super::embedded_content_metadata::infer_project_type_bytes(&bytes)?
        }
    };
    if let Some(expected) = hash {
        crate::state::content_store::validate_digest(expected, 40)?;
        if sha1_smol::Sha1::from(&bytes[..]).hexdigest() != expected {
            bail!(ErrorKind::InputError(
                "content bytes do not match the expected hash".to_string(),
            ));
        }
    }
    let (mut output, temporary) = state.content_store.temporary().await?;
    tokio::io::AsyncWriteExt::write_all(&mut output, &bytes).await?;
    output.sync_all().await?;
    drop(output);
    let stored_file =
        state.content_store.import_file(&temporary, state).await?;
    let folder =
        install_content_folder(instance_id, project_type, state).await?;
    install_stored_file(
        instance_id,
        InstallContent {
            requested_path: &format!("{folder}/{file_name}"),
            stored_file: &stored_file,
            project_type,
            source_kind,
            origin: project_id.zip(version_id).map(
                |(project_id, version_id)| ContentOrigin {
                    project_id,
                    version_id,
                },
            ),
            enabled_override: None,
            previous_path: None,
        },
        state,
    )
    .await
}

async fn install_content_folder(
    instance_id: &str,
    project_type: ProjectType,
    state: &State,
) -> crate::Result<&'static str> {
    if project_type != ProjectType::ResourcePack {
        return Ok(project_type.get_folder());
    }
    let content_set =
        content_rows::get_applied_content_set(instance_id, &state.pool)
            .await?
            .ok_or_else(|| {
                ErrorKind::InputError(format!(
                    "instance {instance_id} has no applied content set"
                ))
            })?;
    Ok(project_type.get_folder_for_game_version(&content_set.game_version))
}

pub(crate) async fn content_source_kind_for_project_path(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<Option<ContentSourceKind>> {
    let scope = resolve_content_scope(instance_id, None, &state.pool).await?;
    let Some(file) = content_rows::get_instance_file_by_relative_path(
        &scope.instance.id,
        project_path,
        &state.pool,
    )
    .await?
    else {
        return Ok(None);
    };
    let entries =
        content_rows::get_content_entries(&scope.content_set_id, &state.pool)
            .await?;

    Ok(entries.into_iter().find_map(|entry| {
        (entry.file_id.as_deref() == Some(file.id.as_str()))
            .then_some(entry.source_kind)
    }))
}

pub(crate) async fn is_project_locked(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<bool> {
    let scope = resolve_content_scope(instance_id, None, &state.pool).await?;
    content_rows::is_instance_file_locked(
        &scope.instance.id,
        project_path,
        &state.pool,
    )
    .await
}

pub(crate) async fn set_project_locked(
    instance_id: &str,
    project_path: &str,
    locked: bool,
    state: &State,
) -> crate::Result<()> {
    let _content_lock = state.instance_locks.lock_content(instance_id).await;
    let scope = resolve_content_scope(instance_id, None, &state.pool).await?;
    content_rows::set_instance_file_locked(
        &scope.instance.id,
        project_path,
        locked,
        &state.pool,
    )
    .await
}

pub(crate) async fn rename_project_companion_file(
    instance_id: &str,
    old_project_path: &str,
    new_project_path: &str,
    state: &State,
) -> crate::Result<()> {
    let project_type = ProjectType::get_from_parent_folder(new_project_path);
    if project_type == Some(ProjectType::ShaderPack) {
        let scope =
            resolve_content_scope(instance_id, None, &state.pool).await?;
        let base = instance_full_path(&state.directories, &scope.instance);

        let old_txt_path = base.join(format!(
            "{}.txt",
            old_project_path.trim_end_matches(".disabled")
        ));
        let new_txt_path = base.join(format!(
            "{}.txt",
            new_project_path.trim_end_matches(".disabled")
        ));

        if old_txt_path.exists() {
            if new_txt_path.exists()
                && io::canonicalize(&old_txt_path)?
                    == io::canonicalize(&new_txt_path)?
            {
                return Ok(());
            }

            io::copy(&old_txt_path, &new_txt_path).await?;
            io::remove_file(&old_txt_path).await?;
        }
    }

    Ok(())
}

pub(crate) async fn list_project_files(
    instance_id: &str,
    state: &State,
) -> crate::Result<Vec<InstalledContentFile>> {
    let scope = resolve_content_scope(instance_id, None, &state.pool).await?;
    let entries =
        content_rows::get_content_entries(&scope.content_set_id, &state.pool)
            .await?;
    let files =
        content_rows::get_instance_files(&scope.instance.id, &state.pool)
            .await?
            .into_iter()
            .map(|file| (file.id.clone(), file))
            .collect::<std::collections::HashMap<_, _>>();

    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            let file = files.get(entry.file_id.as_ref()?)?;
            Some(InstalledContentFile {
                relative_path: file.relative_path.clone(),
                project_id: entry.project_id,
                enabled: entry.enabled && file.enabled,
            })
        })
        .collect())
}

pub(crate) fn instance_full_path(
    directories: &DirectoryInfo,
    instance: &Instance,
) -> PathBuf {
    directories.instances_dir().join(&instance.path)
}

pub(super) async fn upsert_entry_for_file(
    scope: &ContentScope,
    file: &InstanceFile,
    project_type: ProjectType,
    project_id: Option<&str>,
    version_id: Option<&str>,
    source_kind: ContentSourceKind,
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
) -> crate::Result<()> {
    content_rows::upsert_content_entry_from_parts(
        content_rows::UpsertContentEntry {
            instance_id: &scope.instance.id,
            content_set_id: &scope.content_set_id,
            file_id: Some(&file.id),
            project_type,
            project_id,
            version_id,
            source_kind,
            server_requirement: ContentRequirement::Required,
            client_requirement: ContentRequirement::Required,
            enabled: file.enabled,
        },
        tx,
    )
    .await?;

    Ok(())
}
