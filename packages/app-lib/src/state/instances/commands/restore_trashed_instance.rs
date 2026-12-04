use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

use crate::State;
use crate::event::{InstancePayloadType, emit::emit_instance};
use crate::state::attached_world_data::AttachedWorldData;
use crate::state::{
    ContentEntry, ContentSet, ContentSourceKind, Instance, InstanceFile,
    InstanceLink, InstanceMetadata, SyncedOption,
};
use crate::util::io;
use crate::worlds::WorldType;

use super::super::adapters::sqlite::{
    content_rows, instance_rows, screenshot_rows,
};
use super::super::watcher::watch_instance_folder;
use super::remove_instance::clear_generated_file_cleanup;
use super::trash_snapshot;

const RECOVERY_MARKER_PREFIX: &str = ".modrinth-restore-";

#[derive(Serialize, Deserialize)]
struct TrashedInstance {
    metadata: InstanceMetadata,
    sets: Vec<ContentSet>,
    files: Vec<InstanceFile>,
    entries: Vec<ContentEntry>,
    #[serde(default)]
    screenshots: Vec<screenshot_rows::ScreenshotRow>,
    #[serde(default)]
    locked_files: HashSet<String>,
    #[serde(default)]
    worlds: Vec<(WorldType, String, AttachedWorldData)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RecoveryFile {
    Encrypted,
    Legacy(Uuid),
}

fn legacy_marker(folder: &Path, token: Uuid) -> PathBuf {
    folder.join(format!("{RECOVERY_MARKER_PREFIX}{token}"))
}

pub(super) async fn save_trash_record(
    instance_id: &str,
    folder: &Path,
    state: &State,
) -> crate::Result<[u8; 12]> {
    anyhow::ensure!(
        tokio::fs::symlink_metadata(folder).await?.is_dir(),
        "the instance path is not a directory"
    );
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .context("could not find the instance record to save for recovery")?;
    let sets =
        content_rows::get_content_sets_for_instance(instance_id, &state.pool)
            .await?;
    let files =
        content_rows::get_instance_files(instance_id, &state.pool).await?;
    let mut entries = Vec::new();
    for set in &sets {
        entries.extend(
            content_rows::get_content_entries(&set.id, &state.pool).await?,
        );
    }
    let snapshot = TrashedInstance {
        metadata,
        sets,
        files,
        entries,
        screenshots: screenshot_rows::list_screenshots(
            instance_id,
            &state.pool,
        )
        .await?,
        locked_files: content_rows::get_locked_instance_file_ids(
            instance_id,
            &state.pool,
        )
        .await?,
        worlds: AttachedWorldData::get_all_for_instance(
            instance_id,
            &state.pool,
        )
        .await?
        .into_iter()
        .map(|((world_type, world_id), data)| (world_type, world_id, data))
        .collect(),
    };

    trash_snapshot::write(folder, &serde_json::to_vec(&snapshot)?, &state.pool)
        .await
}

async fn discard_legacy_record(record: &Path, marker: &Path) {
    for path in [record, marker] {
        if let Err(error) = tokio::fs::remove_file(path).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(
                "Failed to clear instance recovery file {}: {error}",
                path.display()
            );
        }
    }
}

pub(crate) async fn restore_trashed_instances(
    state: &State,
) -> crate::Result<Vec<String>> {
    let legacy_dir = state.directories.settings_dir.join("trashed-instances");
    let search_legacy =
        tokio::fs::try_exists(&legacy_dir).await.unwrap_or(false);
    let folders = find_restored_folders(
        &state.directories.instances_dir(),
        &state.pool,
        search_legacy,
    )
    .await?;
    let mut failed_folders = Vec::new();
    for (folder, recovery_file) in folders {
        let _guard = state.synced_options.lock().await;
        match restore_record(&folder, recovery_file, &legacy_dir, &state.pool)
            .await
        {
            Ok(Some(instance)) => {
                watch_instance_folder(
                    &instance.id,
                    &instance.path,
                    &state.file_watcher,
                    &state.directories,
                )
                .await;
                if let Err(error) =
                    emit_instance(&instance.id, InstancePayloadType::Created)
                        .await
                {
                    tracing::warn!(
                        "Failed to emit restored instance {}: {error}",
                        instance.id
                    );
                }
            }
            Ok(None) => {}
            Err(error) => {
                if let Some(name) = folder.file_name() {
                    failed_folders.push(name.to_string_lossy().into_owned());
                }
                tracing::warn!(
                    "Failed to restore instance in {}: {error:#}",
                    folder.display()
                );
            }
        }
    }
    Ok(failed_folders)
}

async fn find_restored_folders(
    instances_dir: &Path,
    pool: &SqlitePool,
    search_legacy: bool,
) -> crate::Result<Vec<(PathBuf, RecoveryFile)>> {
    let registered_paths: HashSet<OsString> =
        instance_rows::list_instances(pool)
            .await?
            .into_iter()
            .map(|instance| OsString::from(instance.path))
            .collect();
    let mut folders = match io::read_dir(instances_dir).await {
        Ok(folders) => folders,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Vec::new());
        }
        Err(error) => return Err(error.into()),
    };
    let mut restored = Vec::new();
    while let Some(folder) = folders.next_entry().await? {
        if registered_paths.contains(&folder.file_name())
            || !folder.file_type().await.is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        let path = folder.path();
        if tokio::fs::symlink_metadata(path.join(trash_snapshot::FILE_NAME))
            .await
            .is_ok_and(|metadata| metadata.is_file())
        {
            restored.push((path, RecoveryFile::Encrypted));
            continue;
        }
        if !search_legacy {
            continue;
        }
        let mut files = match io::read_dir(&path).await {
            Ok(files) => files,
            Err(error) => {
                tracing::debug!(
                    "Could not check {} for a restore marker: {error}",
                    path.display()
                );
                continue;
            }
        };
        while let Some(file) = files.next_entry().await? {
            let name = file.file_name();
            let Some(token) = name
                .to_str()
                .and_then(|name| name.strip_prefix(RECOVERY_MARKER_PREFIX))
                .and_then(|token| Uuid::parse_str(token).ok())
            else {
                continue;
            };
            if file.file_type().await.is_ok_and(|kind| kind.is_file()) {
                restored.push((path.clone(), RecoveryFile::Legacy(token)));
            }
        }
    }
    Ok(restored)
}

async fn restore_record(
    folder: &Path,
    recovery_file: RecoveryFile,
    legacy_dir: &Path,
    pool: &SqlitePool,
) -> crate::Result<Option<Instance>> {
    if !tokio::fs::symlink_metadata(folder)
        .await
        .is_ok_and(|metadata| metadata.is_dir())
    {
        return Ok(None);
    }
    let (data, nonce) = match recovery_file {
        RecoveryFile::Encrypted => {
            let (data, nonce) = trash_snapshot::read(folder, pool).await?;
            (data, Some(nonce))
        }
        RecoveryFile::Legacy(token) => {
            let marker = legacy_marker(folder, token);
            let record = legacy_dir.join(format!("{token}.json"));
            if !tokio::fs::symlink_metadata(marker)
                .await
                .is_ok_and(|metadata| metadata.is_file())
                || !tokio::fs::symlink_metadata(&record)
                    .await
                    .is_ok_and(|metadata| metadata.is_file())
            {
                return Ok(None);
            }
            (io::read(record).await?, None)
        }
    };
    let mut snapshot: TrashedInstance = serde_json::from_slice(&data)?;
    let path = folder
        .file_name()
        .and_then(|name| name.to_str())
        .context("invalid restored instance folder name")?;
    snapshot.metadata.instance.path = path.to_owned();

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    if instance_rows::get_instance_by_path(path, &mut *tx)
        .await?
        .is_some()
        || instance_rows::get_instance_by_id(
            &snapshot.metadata.instance.id,
            &mut *tx,
        )
        .await?
        .is_some()
    {
        return Ok(None);
    }
    register_snapshot(&mut snapshot, &mut tx).await?;
    clear_generated_file_cleanup(&snapshot.metadata.instance.id, &mut *tx)
        .await?;
    tx.commit().await?;

    if let Some(nonce) = nonce
        && let Err(error) = trash_snapshot::discard(folder, &nonce).await
    {
        tracing::warn!(
            "Failed to clear instance recovery file in {}: {error:#}",
            folder.display()
        );
    }
    if let RecoveryFile::Legacy(token) = recovery_file {
        discard_legacy_record(
            &legacy_dir.join(format!("{token}.json")),
            &legacy_marker(folder, token),
        )
        .await;
    }
    Ok(Some(snapshot.metadata.instance))
}

async fn register_snapshot(
    snapshot: &mut TrashedInstance,
    tx: &mut Transaction<'_, Sqlite>,
) -> crate::Result<()> {
    if let Some(attachment) = &snapshot.metadata.shared_instance
        && instance_rows::shared_instance_link_conflicts(
            &snapshot.metadata.instance.id,
            &attachment.id,
            &mut **tx,
        )
        .await?
    {
        detach_snapshot(snapshot);
    }
    let instance = &snapshot.metadata.instance;
    let groups = instance_rows::list_instance_groups(&mut **tx).await?;
    snapshot
        .metadata
        .group_ids
        .retain(|id| groups.iter().any(|(group, _)| group == id));
    instance_rows::insert_instance(instance, tx).await?;
    for set in &snapshot.sets {
        content_rows::insert_content_set(set, tx).await?;
    }
    for file in &snapshot.files {
        content_rows::upsert_instance_file(file, tx).await?;
        if snapshot.locked_files.contains(&file.id) {
            content_rows::insert_instance_file_lock(&file.id, &mut **tx)
                .await?;
        }
    }
    for entry in &snapshot.entries {
        content_rows::insert_content_entry(entry, tx).await?;
    }
    for screenshot in &snapshot.screenshots {
        screenshot_rows::insert_screenshot(screenshot, tx).await?;
        if let Some(group) = &screenshot.group_id {
            screenshot_rows::restore_group_membership(
                &screenshot.id,
                group,
                tx,
            )
            .await?;
        }
    }
    for (world_type, world_id, data) in &snapshot.worlds {
        data.insert_for_world(&instance.id, *world_type, world_id, &mut **tx)
            .await?;
    }
    instance_rows::update_instance_icon_config(
        &instance.id,
        snapshot.metadata.icon_config.as_ref(),
        tx,
    )
    .await?;
    instance_rows::set_instance_quarantined(
        &instance.id,
        snapshot.metadata.quarantined,
        tx,
    )
    .await?;
    crate::install::recovery::restore_instance_links(&snapshot.metadata, tx)
        .await?;

    let options = snapshot.metadata.synced_options;
    for (option, enabled) in [
        (SyncedOption::GameOptions, options.game_options),
        (SyncedOption::CommandHistory, options.command_history),
        (
            SyncedOption::MultiplayerServers,
            options.multiplayer_servers,
        ),
        (SyncedOption::CreativeHotbars, options.creative_hotbars),
        (SyncedOption::Screenshots, options.screenshots),
        (SyncedOption::ResourcePacks, options.resource_packs),
        (SyncedOption::DataPacks, options.data_packs),
    ] {
        instance_rows::upsert_instance_sync_preference(
            &instance.id,
            option,
            enabled,
            &mut **tx,
        )
        .await?;
    }
    Ok(())
}

fn detach_snapshot(snapshot: &mut TrashedInstance) {
    let metadata = &mut snapshot.metadata;
    metadata.shared_instance = None;
    if matches!(
        metadata.link,
        InstanceLink::SharedInstance { .. }
            | InstanceLink::ModrinthHosting { .. }
    ) {
        metadata.link = metadata
            .link
            .retained_shared_modpack_link()
            .unwrap_or(InstanceLink::Unmanaged);
    }
    let standalone_source = match metadata.link {
        InstanceLink::ModrinthModpack { .. } => {
            ContentSourceKind::ModrinthModpack
        }
        _ => ContentSourceKind::Local,
    };
    for kind in std::iter::once(&mut metadata.applied_content_set.source_kind)
        .chain(snapshot.sets.iter_mut().map(|set| &mut set.source_kind))
    {
        if matches!(
            *kind,
            ContentSourceKind::SharedInstance
                | ContentSourceKind::ModrinthHosting
        ) {
            *kind = standalone_source;
        }
    }
    for entry in &mut snapshot.entries {
        if matches!(
            entry.source_kind,
            ContentSourceKind::SharedInstance
                | ContentSourceKind::ModrinthHosting
        ) {
            entry.source_kind = ContentSourceKind::Local;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        ContentSetStatus, ContentSetSyncStatus, InstanceInstallStage,
        InstanceLaunchOverrides, InstanceSyncedOptions, LauncherFeatureVersion,
        ModLoader, ReleaseChannel, SharedInstanceAttachment,
        SharedInstanceAttachmentInput, SharedInstanceRole,
    };
    use crate::worlds::DisplayStatus;

    async fn setup_database() -> crate::Result<SqlitePool> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(pool)
    }

    fn snapshot() -> TrashedInstance {
        let now = chrono::Utc::now();
        let instance_id = "local:restored-instance".to_owned();
        let content_set = ContentSet {
            id: "content-set:restored-instance".to_owned(),
            instance_id: instance_id.clone(),
            name: "Default".to_owned(),
            source_kind: ContentSourceKind::Local,
            status: ContentSetStatus::Available,
            game_version: "1.21.11".to_owned(),
            protocol_version: None,
            loader: ModLoader::Fabric,
            loader_version: Some("0.20.1".to_owned()),
            created: now,
            modified: now,
        };
        TrashedInstance {
            metadata: InstanceMetadata {
                instance: Instance {
                    id: instance_id.clone(),
                    path: "Restored Fabric".to_owned(),
                    applied_content_set_id: Some(content_set.id.clone()),
                    install_stage: InstanceInstallStage::Installed,
                    launcher_feature_version:
                        LauncherFeatureVersion::MOST_RECENT,
                    update_channel: ReleaseChannel::Release,
                    name: "Restored Fabric".to_owned(),
                    icon_path: None,
                    created: now,
                    modified: now,
                    last_played: None,
                    submitted_time_played: 10,
                    recent_time_played: 2,
                },
                icon_config: None,
                applied_content_set: content_set.clone(),
                link: InstanceLink::Unmanaged,
                shared_instance: None,
                quarantined: false,
                launch_blocked: false,
                content_locked: false,
                group_ids: vec!["removed-group".to_owned()],
                synced_options: InstanceSyncedOptions {
                    creative_hotbars: true,
                    ..InstanceSyncedOptions::default()
                },
                launch_overrides: InstanceLaunchOverrides::empty(
                    instance_id.clone(),
                ),
            },
            sets: vec![content_set],
            files: vec![InstanceFile {
                id: "frozen-file".to_owned(),
                instance_id: instance_id.clone(),
                relative_path: "mods/frozen.jar".to_owned(),
                file_name: "frozen.jar".to_owned(),
                enabled: true,
                sha1: "frozen-file-hash".to_owned(),
                size: 1,
                missing: false,
                added_at: now,
                modified_at: now,
            }],
            entries: Vec::new(),
            screenshots: vec![
                screenshot_rows::ScreenshotRow {
                    id: "screenshot-in-group".to_owned(),
                    instance_id: instance_id.clone(),
                    file_name: "grouped.png".to_owned(),
                    content_hash: "grouped-hash".to_owned(),
                    file_size: 1,
                    modified_at: 1,
                    created_at: 1,
                    group_id: Some("screenshot-group".to_owned()),
                },
                screenshot_rows::ScreenshotRow {
                    id: "screenshot-in-deleted-group".to_owned(),
                    instance_id,
                    file_name: "ungrouped.png".to_owned(),
                    content_hash: "ungrouped-hash".to_owned(),
                    file_size: 1,
                    modified_at: 1,
                    created_at: 1,
                    group_id: Some("deleted-screenshot-group".to_owned()),
                },
            ],
            locked_files: HashSet::from(["frozen-file".to_owned()]),
            worlds: vec![(
                WorldType::Singleplayer,
                "Hidden world".to_owned(),
                AttachedWorldData {
                    display_status: DisplayStatus::Hidden,
                    ..AttachedWorldData::default()
                },
            )],
        }
    }

    #[tokio::test]
    async fn restores_renamed_instance_with_saved_preferences()
    -> crate::Result<()> {
        let pool = setup_database().await?;
        let snapshot = snapshot();
        let instance_id = &snapshot.metadata.instance.id;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let mut replacement = snapshot.metadata.instance.clone();
        replacement.id = "local:replacement".to_owned();
        replacement.applied_content_set_id = None;
        instance_rows::insert_instance(&replacement, &mut tx).await?;
        sqlx::query("INSERT INTO screenshot_groups (id, name) VALUES ('screenshot-group', 'Group')")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        let scratch = tempfile::tempdir()?;
        let instances_dir = scratch.path().join("profiles");
        let original = instances_dir.join(&snapshot.metadata.instance.path);
        let renamed = instances_dir.join("Restored Fabric (1)");
        let payload = serde_json::to_vec(&snapshot)?;
        for folder in [&original, &renamed] {
            io::create_dir_all(folder).await?;
            trash_snapshot::write(folder, &payload, &pool).await?;
        }

        assert_eq!(
            find_restored_folders(&instances_dir, &pool, false).await?,
            vec![(renamed.clone(), RecoveryFile::Encrypted)]
        );
        assert!(
            restore_record(
                &original,
                RecoveryFile::Encrypted,
                scratch.path(),
                &pool
            )
            .await?
            .is_none()
        );
        restore_record(
            &renamed,
            RecoveryFile::Encrypted,
            scratch.path(),
            &pool,
        )
        .await?
        .context("renamed instance was not restored")?;
        assert!(!renamed.join(trash_snapshot::FILE_NAME).exists());

        let restored = crate::state::get_instance(instance_id, &pool)
            .await?
            .context("instance did not return to the library")?;
        assert_eq!(
            restored.instance.install_stage,
            InstanceInstallStage::Installed
        );
        assert_eq!(restored.instance.submitted_time_played, 10);
        assert_eq!(restored.instance.path, "Restored Fabric (1)");
        assert_eq!(restored.applied_content_set.loader, ModLoader::Fabric);
        assert_eq!(
            restored.applied_content_set.loader_version.as_deref(),
            Some("0.20.1")
        );
        assert!(restored.synced_options.creative_hotbars);
        assert!(restored.group_ids.is_empty());
        assert!(
            content_rows::is_instance_file_locked(
                instance_id,
                "mods/frozen.jar",
                &pool
            )
            .await?
        );
        let world = AttachedWorldData::get_for_world(
            instance_id,
            WorldType::Singleplayer,
            "Hidden world",
            &pool,
        )
        .await?
        .context("hidden world settings were lost")?;
        assert_eq!(world.display_status, DisplayStatus::Hidden);
        let screenshots =
            screenshot_rows::list_screenshots(instance_id, &pool).await?;
        assert_eq!(screenshots.len(), 2);
        assert_eq!(
            screenshots[0].group_id.as_deref(),
            Some("screenshot-group")
        );
        assert_eq!(screenshots[1].group_id, None);
        Ok(())
    }

    #[tokio::test]
    async fn restores_reinstalled_shared_instance_as_a_local_copy()
    -> crate::Result<()> {
        let pool = setup_database().await?;
        let mut snapshot = snapshot();
        let instance_id = snapshot.metadata.instance.id.clone();
        let attachment = SharedInstanceAttachmentInput {
            id: "shared-instance".to_owned(),
            role: SharedInstanceRole::Owner,
            manager_id: None,
            server_manager_name: None,
            server_manager_icon_url: None,
            linked_user_id: Some("local-user".to_owned()),
            status: ContentSetSyncStatus::UpToDate,
            applied_version: Some(1),
            applied_backtrack_version: None,
            latest_version: Some(1),
            restored_from_remote: false,
        };
        snapshot.metadata.shared_instance =
            Some(SharedInstanceAttachment::from(attachment.clone()));
        snapshot.metadata.link = InstanceLink::SharedInstance {
            modpack_project_id: Some("modpack".to_owned()),
            modpack_version_id: Some("version".to_owned()),
        };
        snapshot.sets[0].source_kind = ContentSourceKind::SharedInstance;
        snapshot.metadata.applied_content_set.source_kind =
            ContentSourceKind::SharedInstance;

        let mut installed = snapshot.metadata.instance.clone();
        installed.id = "local:reinstalled".to_owned();
        installed.path = "Reinstalled".to_owned();
        let mut installed_set = snapshot.sets[0].clone();
        installed_set.id = "content-set:reinstalled".to_owned();
        installed_set.instance_id = installed.id.clone();
        installed.applied_content_set_id = Some(installed_set.id.clone());
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        instance_rows::insert_instance(&installed, &mut tx).await?;
        content_rows::insert_content_set(&installed_set, &mut tx).await?;
        tx.commit().await?;
        crate::state::attach_shared_instance(
            &installed.id,
            attachment.clone(),
            &pool,
        )
        .await?;

        let scratch = tempfile::tempdir()?;
        let folder = scratch.path().join("Recovered");
        io::create_dir_all(folder.join("saves")).await?;
        let world_file = folder.join("saves/level.dat");
        io::write(&world_file, b"saved world data").await?;
        trash_snapshot::write(&folder, &serde_json::to_vec(&snapshot)?, &pool)
            .await?;
        restore_record(&folder, RecoveryFile::Encrypted, scratch.path(), &pool)
            .await?
            .context("shared instance folder was not restored")?;

        let recovered = crate::state::get_instance(&instance_id, &pool)
            .await?
            .context("local copy was not registered")?;
        assert!(recovered.shared_instance.is_none());
        assert!(
            matches!(recovered.link, InstanceLink::ModrinthModpack { project_id, version_id }
            if project_id == "modpack" && version_id == "version")
        );
        assert_eq!(
            recovered.applied_content_set.source_kind,
            ContentSourceKind::ModrinthModpack
        );
        assert_eq!(io::read(&world_file).await?, b"saved world data");
        assert!(
            crate::state::attach_shared_instance(
                &instance_id,
                attachment.clone(),
                &pool
            )
            .await
            .is_err()
        );
        let reinstalled = crate::state::get_instance(&installed.id, &pool)
            .await?
            .and_then(|instance| instance.shared_instance)
            .context("reinstalled instance lost its shared link")?;
        assert_eq!(reinstalled.id, attachment.id);
        Ok(())
    }
}
