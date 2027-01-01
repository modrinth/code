use super::super::DesyncServerMode;
use super::super::synced_options::{
    get_global_options, instance_is_running, instance_option_enabled,
    option_can_apply_while_running, sync_files_are_protected,
};
use super::reconciliation::{participating, save_library, synced_instance_ids};
use super::storage::{cache_pack, read_library, write_library};
use super::{
    PackLibrary, PackPlacement, PackSyncPreview, PackSyncTarget, SyncedPack,
    pack_option, version_compatible,
};
use crate::event::{InstancePayloadType, emit::emit_instance};
use crate::state::content_store::ReadableContent;
use crate::state::instances::commands;
use crate::state::{
    CacheBehaviour, CachedEntry, ContentItem, ContentSourceKind,
    InstanceMetadata, ProjectType, State, SyncedOption, SyncedPackInfo,
};
use crate::util::io;
use crate::{ErrorKind, InvalidPack};
use anyhow::{Context, bail};
use std::io::{Error as IoError, Read};
use std::path::Path;
use uuid::Uuid;

async fn source(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<(InstanceMetadata, ContentItem)> {
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    super::super::projects::ensure_metadata_content_unlocked(&metadata)?;
    let option = ProjectType::get_from_parent_folder(project_path)
        .and_then(|project_type| pack_option(project_type).ok());
    if sync_files_are_protected(&metadata)
        || (!option.is_some_and(option_can_apply_while_running)
            && instance_is_running(&metadata, state).await?)
    {
        bail!(ErrorKind::InputError(
            "close the instance before syncing its packs".to_string(),
        ));
    }
    let item = commands::list_pack_content(instance_id, state)
        .await?
        .into_iter()
        .find(|item| item.file_path == project_path)
        .ok_or(ErrorKind::InputError(
            "this pack could not be found in the instance".to_string(),
        ))?;
    pack_option(item.project_type)?;
    if item
        .source_kind
        .is_some_and(|kind| kind != ContentSourceKind::Local)
    {
        bail!(ErrorKind::InputError(
            "managed content cannot be added to pack syncing".to_string(),
        ));
    }
    Ok((metadata, item))
}

pub(super) async fn pack_from_item(
    mut item: ContentItem,
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<SyncedPack> {
    pack_option(item.project_type)?;
    if !path_util::is_safe_file_name(&item.file_name)
        || item.file_path
            != format!("{}/{}", item.project_type.get_folder(), item.file_name)
    {
        bail!(ErrorKind::InvalidPack(InvalidPack::InvalidPath));
    }
    let file = crate::state::instances::adapters::sqlite::content_rows::get_instance_file_by_relative_path(&metadata.instance.id, &item.file_path, &state.pool).await?
		.ok_or(ErrorKind::InvalidPack(InvalidPack::NotRegistered))?;
    let game_versions = if let Some(version) = &item.version {
        CachedEntry::get_version(
            &version.id,
            None,
            &state.pool,
            &state.api_semaphore,
        )
        .await?
        .ok_or(ErrorKind::InvalidPack(InvalidPack::UnverifiedCompatibility))?
        .game_versions
    } else {
        vec![metadata.applied_content_set.game_version.clone()]
    };

    let source = state
        .content_store
        .read_path(&file, &metadata.instance.path)
        .await?;
    let (sha1, sha512, size) =
        cache_pack(source, item.project_type, state).await?;
    let selected = if item.project_type == ProjectType::ResourcePack {
        match super::selection::selected_in_instance(
            metadata,
            &item.file_path,
            state,
        )
        .await
        {
            Ok(selected) => selected,
            Err(error) => {
                tracing::warn!(
                    "Could not read resource-pack selection from {}: {error}",
                    metadata.instance.id
                );
                None
            }
        }
    } else {
        None
    };
    item.file_name = item.file_name.trim_end_matches(".disabled").to_string();
    item.size = size;
    item.file_path.clear();
    item.synced_pack = None;
    item.locked = false;
    item.has_update = false;
    item.update_version_id = None;
    Ok(SyncedPack {
        blob_sha512: Some(sha512),
        migration_error: None,
        item,
        sha1,
        game_versions,
        selected,
    })
}

pub(super) async fn validate_pack(
    path: &Path,
    project_type: ProjectType,
) -> crate::Result<()> {
    let path = path.to_owned();
    io::read_batch(move |fs| -> crate::Result<()> {
        let mut archive = fs
            .open_zip(&path)
            .context(ErrorKind::InvalidPack(InvalidPack::NotZip))?;
        let mut metadata = String::new();
        let file = archive
            .by_name("pack.mcmeta")
            .context(ErrorKind::InvalidPack(InvalidPack::MissingMetadata))?;
        if file.size() > 1024 * 1024 {
            bail!(ErrorKind::InvalidPack(InvalidPack::MetadataTooLarge));
        }
        file.take(1024 * 1024 + 1).read_to_string(&mut metadata)?;

        let value: serde_json::Value = serde_json::from_str(&metadata)?;
        let (prefix, other_prefix) = match project_type {
            ProjectType::ResourcePack => ("assets/", "data/"),
            ProjectType::DataPack => ("data/", "assets/"),
            _ => bail!(ErrorKind::InvalidPack(InvalidPack::UnsupportedType)),
        };
        let mut has_prefix = false;
        let mut has_other_prefix = false;
        for name in archive.file_names() {
            let name = name?;
            has_prefix |= name.starts_with(prefix);
            has_other_prefix |= name.starts_with(other_prefix);
        }
        if !value.get("pack").is_some_and(serde_json::Value::is_object)
            || (!has_prefix && has_other_prefix)
        {
            bail!(ErrorKind::InvalidPack(InvalidPack::WrongType));
        }
        Ok(())
    })
    .await
}

fn existing_pack<'a>(
    library: &'a PackLibrary,
    candidate: &SyncedPack,
) -> Option<(&'a String, &'a SyncedPack)> {
    library.packs.iter().find(|(_, pack)| {
        pack.item.project_type == candidate.item.project_type
            && (pack.sha1 == candidate.sha1
                || candidate.item.project.as_ref().is_some_and(|project| {
                    pack.item
                        .project
                        .as_ref()
                        .is_some_and(|existing| existing.id == project.id)
                }))
    })
}

pub async fn get_pack_sync_preview(
    instance_id: &str,
    project_path: &str,
) -> crate::Result<PackSyncPreview> {
    let state = State::get().await?;
    let (metadata, item) = source(instance_id, project_path, &state).await?;
    let candidate = pack_from_item(item, &metadata, &state).await?;
    let library = read_library(&state).await?;
    let existing = existing_pack(&library, &candidate);
    let pack = existing.map_or(&candidate, |(_, pack)| pack);
    let versions = if let Some(project) = &pack.item.project {
        Some(
            CachedEntry::get_project_versions(
                &project.id,
                Some(CacheBehaviour::MustRevalidate),
                &state.pool,
                &state.api_semaphore,
            )
            .await?
            .unwrap_or_default(),
        )
    } else {
        None
    };
    let global = get_global_options().await?;
    let instances = crate::state::list_instances(&state.pool)
        .await?
        .iter()
        .map(|instance| {
            let excluded = existing.is_some_and(|(id, _)| {
                library
                    .instances
                    .get(&instance.instance.id)
                    .and_then(|items| items.get(id))
                    .is_some_and(|placement| placement.excluded)
            });
            PackSyncTarget {
                instance_id: instance.instance.id.clone(),
                name: instance.instance.name.clone(),
                game_version: instance.applied_content_set.game_version.clone(),
                compatible: versions.as_ref().map_or_else(
                    || {
                        pack.game_versions.contains(
                            &instance.applied_content_set.game_version,
                        )
                    },
                    |versions| {
                        versions.iter().any(|version| {
                            version_compatible(pack, version, instance)
                        })
                    },
                ),
                participating: participating(instance, pack, global)
                    && (instance.instance.id == instance_id || !excluded),
            }
        })
        .collect();
    Ok(PackSyncPreview {
        pack: pack.item.clone(),
        instances,
    })
}

pub async fn sync_pack(
    instance_id: &str,
    project_path: &str,
) -> crate::Result<()> {
    sync_pack_inner(instance_id, project_path, false).await
}

pub(in crate::api::instance) async fn seed_from_instance(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    super::super::projects::ensure_metadata_content_unlocked(metadata)?;
    let instance_id = &metadata.instance.id;
    let items = commands::list_pack_content(instance_id, state).await?;
    let mut candidates = Vec::new();
    for item in items {
        if pack_option(item.project_type).ok() != Some(option)
            || item
                .source_kind
                .is_some_and(|kind| kind != ContentSourceKind::Local)
        {
            continue;
        }
        let candidate = match pack_from_item(item.clone(), metadata, state)
            .await
        {
            Ok(candidate) => candidate,
            Err(error)
                if matches!(
                    error.downcast_ref(),
                    Some(ErrorKind::InvalidPack(_))
                ) || error.is::<serde_json::Error>()
                    || error.is::<IoError>() =>
            {
                tracing::warn!(
                    "Skipping pack {} from instance {instance_id} while initializing pack sync: {error}",
                    item.file_path
                );

                continue;
            }
            Err(error) => return Err(error),
        };
        candidates.push((item, candidate));
    }

    let mut library = read_library(state).await?;
    for placements in library.instances.values_mut() {
        for (id, placement) in placements {
            if library.packs.get(id).is_some_and(|pack| {
                pack_option(pack.item.project_type).ok() == Some(option)
            }) {
                placement.suspended = true;
                placement.is_source = false;
            }
        }
    }
    if option == SyncedOption::ResourcePacks {
        library.resource_pack_observations.clear();
        library.resource_pack_incompatible_observations.clear();
    }
    for (item, mut pack) in candidates {
        let id = existing_pack(&library, &pack)
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        pack.item.id = id.clone();
        library.packs.insert(id.clone(), pack);
        library
            .instances
            .entry(instance_id.clone())
            .or_default()
            .insert(
                id,
                PackPlacement {
                    is_source: true,
                    path: item.file_path,
                    sha1: item.id,
                    enabled: item.enabled,
                    content_set_id: metadata.applied_content_set.id.clone(),
                    ..Default::default()
                },
            );
    }
    if let Err(error) =
        super::selection::capture_source_order(metadata, &mut library, state)
            .await
    {
        tracing::warn!(
            "Could not read the source resource-pack order for {instance_id}: {error}"
        );
    }
    write_library(&library, state).await
}

pub(in crate::api::instance) async fn sync_new_pack(
    instance_id: &str,
    project_path: &str,
) {
    let Some(_) = ProjectType::get_from_parent_folder(project_path)
        .and_then(|project_type| pack_option(project_type).ok())
    else {
        return;
    };
    if let Err(error) = sync_pack_inner(instance_id, project_path, true).await {
        tracing::warn!(
            "Installed {project_path} in {instance_id}, but could not sync it: {error}"
        );
    }
}

async fn sync_pack_inner(
    instance_id: &str,
    project_path: &str,
    automatic: bool,
) -> crate::Result<()> {
    loop {
        match sync_pack_once(instance_id, project_path, automatic).await {
            Err(error)
                if matches!(
                    error.downcast_ref::<crate::ErrorKind>(),
                    Some(crate::ErrorKind::PackSyncChanged)
                ) =>
            {
                tokio::task::yield_now().await;
            }
            result => return result,
        }
    }
}

async fn sync_pack_once(
    instance_id: &str,
    project_path: &str,
    automatic: bool,
) -> crate::Result<()> {
    let state = State::get().await?;
    let initial_metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_owned()))?;
    let mut preparation =
        super::worker::Preparation::new(&state, &initial_metadata).await;
    let global = get_global_options().await?;
    if automatic {
        let metadata = crate::state::get_instance(instance_id, &state.pool)
            .await?
            .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
        let option = ProjectType::get_from_parent_folder(project_path)
            .and_then(|project_type| pack_option(project_type).ok());
        if !option.is_some_and(|option| {
            global.get(option) && instance_option_enabled(&metadata, option)
        }) {
            return Ok(());
        }
    }
    let mut library = preparation.library().await?;
    let (metadata, item, candidate) = preparation
        .run(&library, async {
            let (metadata, item) =
                source(instance_id, project_path, &state).await?;
            let candidate =
                pack_from_item(item.clone(), &metadata, &state).await?;
            Ok((metadata, item, candidate))
        })
        .await?;
    if let Err(error) =
        super::selection::capture(&metadata, &mut library, &state).await
    {
        tracing::warn!(
            "Could not capture resource-pack selection before syncing {project_path}: {error}"
        );
    }
    let (id, mut pack) =
        if let Some((id, existing)) = existing_pack(&library, &candidate) {
            let mut existing = existing.clone();
            if existing.selected.is_none() {
                existing.selected = candidate.selected;
            }
            (id.clone(), existing)
        } else {
            (Uuid::new_v4().to_string(), candidate)
        };
    if automatic
        && library
            .instances
            .get(instance_id)
            .and_then(|placements| placements.get(&id))
            .is_some_and(|placement| placement.excluded)
    {
        return Ok(());
    }
    if !participating(&metadata, &pack, global) {
        bail!(ErrorKind::InputError(
            "enable pack syncing in app settings and turn off this instance's override first"
                .to_string(),
        ));
    }
    let previous = library
        .instances
        .get(instance_id)
        .and_then(|placements| placements.get(&id));
    let resource_pack_selection_path = previous.and_then(|placement| {
        placement.resource_pack_selection_path.clone().or_else(|| {
            (!placement.path.is_empty()).then(|| placement.path.clone())
        })
    });
    let resource_pack_selection_pending = previous
        .is_some_and(|placement| placement.resource_pack_selection_pending);
    pack.item.id = id.clone();
    library.packs.insert(id.clone(), pack);
    library
        .instances
        .entry(instance_id.to_string())
        .or_default()
        .insert(
            id,
            PackPlacement {
                is_source: true,
                path: item.file_path,
                sha1: item.id,
                enabled: item.enabled,
                content_set_id: metadata.applied_content_set.id.clone(),
                resource_pack_selection_path,
                resource_pack_selection_pending,
                ..Default::default()
            },
        );
    if let Err(error) =
        super::selection::capture_source_order(&metadata, &mut library, &state)
            .await
    {
        tracing::warn!(
            "Could not read the source resource-pack order for {instance_id}: {error}"
        );
    }
    save_library(&mut library, &state).await?;
    emit_instance(instance_id, InstancePayloadType::Synced).await?;
    Ok(())
}

pub async fn list_synced_packs(
    project_type: ProjectType,
) -> crate::Result<Vec<ContentItem>> {
    let option = pack_option(project_type)?;
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    super::super::synced_options::capture_sources(&state, &[option]).await?;
    let library = read_library(&state).await?;
    let global = get_global_options().await?;
    let instances = crate::state::list_instances(&state.pool).await?;
    Ok(library
        .packs
        .iter()
        .filter(|(_, pack)| pack.item.project_type == project_type)
        .map(|(id, pack)| {
            let mut item = pack.item.clone();
            item.synced_pack = Some(SyncedPackInfo {
                id: id.clone(),
                instance_ids: synced_instance_ids(
                    id, &library, &instances, global,
                ),
                update_pending: pack.migration_error.is_some()
                    || library
                        .instances
                        .values()
                        .filter_map(|placements| placements.get(id))
                        .any(|placement| {
                            !placement.excluded
                                && !placement.suspended
                                && (placement.pending
                                    || placement.error.is_some()
                                    || placement.enabled != pack.item.enabled)
                        }),
            });
            item
        })
        .collect())
}

pub async fn upload_synced_pack(
    path: &Path,
    project_type: ProjectType,
    game_versions: Vec<String>,
) -> crate::Result<()> {
    let option = pack_option(project_type)?;
    if game_versions.is_empty() {
        bail!(ErrorKind::InputError(
            "select the Minecraft versions this pack supports".to_string(),
        ));
    }
    let state = State::get().await?;
    if !get_global_options().await?.get(option) {
        bail!(ErrorKind::InputError(
            "enable pack syncing before adding packs".to_string(),
        ));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| path_util::is_safe_file_name(name))
        .ok_or(ErrorKind::InputError("invalid pack filename".to_string()))?
        .to_string();

    let (sha1, sha512, size) = cache_pack(
        ReadableContent::Local(path.to_owned()),
        project_type,
        &state,
    )
    .await?;

    let _guard = state.synced_options.lock().await;

    if !get_global_options().await?.get(option) {
        bail!(ErrorKind::InputError(
            "pack syncing was disabled while preparing the upload".to_owned(),
        ));
    }
    let mut library = read_library(&state).await?;
    if library
        .packs
        .values()
        .any(|pack| pack.sha1 == sha1 && pack.item.project_type == project_type)
    {
        return Ok(());
    }
    let id = Uuid::new_v4().to_string();
    library.packs.insert(
        id.clone(),
        SyncedPack {
            blob_sha512: Some(sha512),
            migration_error: None,
            sha1: sha1.clone(),
            game_versions,
            selected: (project_type == ProjectType::ResourcePack)
                .then_some(false),
            item: ContentItem {
                id,
                file_name,
                file_path: String::new(),
                size,
                hash: Some(sha1),
                enabled: true,
                locked: false,
                project_type,
                project: None,
                version: None,
                environment: None,
                owner: None,
                has_update: false,
                update_version_id: None,
                date_added: Some(chrono::Utc::now().to_rfc3339()),
                source_kind: Some(ContentSourceKind::Local),
                embedded_metadata: None,
                synced_pack: None,
            },
        },
    );
    save_library(&mut library, &state).await
}

async fn apply_requested_packs(instance_id: Option<&str>) -> crate::Result<()> {
    if let Some(id) = instance_id {
        super::worker::flush(id)
            .await
            .map_err(|error| anyhow::anyhow!("{error}"))?;
    }
    Ok(())
}

pub async fn set_synced_pack_enabled(
    pack_id: &str,
    enabled: bool,
    instance_id: Option<&str>,
) -> crate::Result<()> {
    let state = State::get().await?;
    let guard = state.synced_options.lock().await;
    super::super::synced_options::capture_sources(
        &state,
        &[SyncedOption::ResourcePacks],
    )
    .await?;
    let mut library = read_library(&state).await?;
    let pack = library
        .packs
        .get_mut(pack_id)
        .ok_or(ErrorKind::InputError("unknown synced pack".to_string()))?;
    pack_option(pack.item.project_type)?;
    pack.item.enabled = enabled;
    save_library(&mut library, &state).await?;
    drop(guard);
    apply_requested_packs(instance_id).await
}

pub async fn remove_synced_pack(
    pack_id: &str,
    instance_id: Option<&str>,
) -> crate::Result<()> {
    let state = State::get().await?;
    let guard = state.synced_options.lock().await;
    super::super::synced_options::capture_sources(
        &state,
        &[SyncedOption::ResourcePacks],
    )
    .await?;
    let mut library = read_library(&state).await?;
    let pack = library
        .packs
        .get(pack_id)
        .ok_or(ErrorKind::InputError("unknown synced pack".to_string()))?;
    pack_option(pack.item.project_type)?;
    library.packs.remove(pack_id);
    save_library(&mut library, &state).await?;
    drop(guard);
    apply_requested_packs(instance_id).await
}

pub async fn desync_pack(
    instance_id: &str,
    pack_id: &str,
    mode: DesyncServerMode,
) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    super::super::projects::ensure_metadata_content_unlocked(&metadata)?;
    if sync_files_are_protected(&metadata) {
        bail!(ErrorKind::InputError(
            "wait for the instance to finish installing before changing pack syncing"
                .to_string(),
        ));
    }
    let mut library = read_library(&state).await?;
    let pack = library
        .packs
        .get(pack_id)
        .ok_or(ErrorKind::InputError("unknown synced pack".to_string()))?;
    pack_option(pack.item.project_type)?;
    let placement = library
        .instances
        .get_mut(instance_id)
        .and_then(|items| items.get_mut(pack_id))
        .ok_or(ErrorKind::InputError(
            "this pack is not synced in this instance".to_string(),
        ))?;
    placement.excluded = true;
    if mode == DesyncServerMode::RemoveFromOtherInstances {
        library.packs.remove(pack_id);
        save_library(&mut library, &state).await?;
    } else {
        write_library(&library, &state).await?;
    }
    emit_instance(instance_id, InstancePayloadType::Synced).await?;
    Ok(())
}
