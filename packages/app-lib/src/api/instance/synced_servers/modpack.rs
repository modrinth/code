use super::super::synced_options::{
    instance_dir, instance_is_running, read_nbt,
};
use super::SERVERS_FILE;
use super::codec::{read_servers, servers_from_root, write_servers};
use super::operations::{compose_instance, effective, participating};
use super::storage::{load_local, write_local_rows};
use super::types::{LocalServer, ServerSource};
use crate::state::{CachedEntry, InstanceLink, InstanceMetadata};
use crate::util::fetch::{DownloadMeta, DownloadReason, fetch_mirrors};
use crate::{ErrorKind, State};
use quartz_nbt::NbtCompound;
use std::io::{BufReader, Cursor};
use uuid::Uuid;

pub(crate) const MODPACK_SERVER_PATHS: [&str; 3] = [
    "servers.dat",
    "config/yosbr/servers.dat",
    "config/defaultoptions/servers.dat",
];

pub(crate) async fn capture_modpack_server_override(
    instance_id: &str,
    source_path: Option<&str>,
) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let servers = if let Some(source_path) = source_path {
        let path = instance_dir(&metadata, &state).join(source_path);
        read_servers(&path).await?
    } else {
        Vec::new()
    };
    replace_modpack_servers(&metadata, servers, &state).await?;
    // Installation owns these files until the new projection has been written.
    if participating(&metadata, &state).await?
        && !instance_is_running(&metadata, &state).await?
    {
        compose_instance(&metadata, &state).await?;
    }
    Ok(())
}

pub(crate) async fn discard_modpack_servers(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    discard_modpack_servers_for_instance(&metadata, state).await?;
    if effective(&metadata, state).await? {
        compose_instance(&metadata, state).await?;
    }
    Ok(())
}

async fn discard_modpack_servers_for_instance(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    let old_pack_servers = load_local(&metadata.instance.id, state)
        .await?
        .into_iter()
        .filter(|server| server.source == ServerSource::Modpack)
        .collect::<Vec<_>>();
    if !old_pack_servers.is_empty() {
        let path = instance_dir(metadata, state).join(SERVERS_FILE);
        let mut servers = read_servers(&path).await?;
        let mut changed = false;
        for old in old_pack_servers {
            if let Some(index) =
                servers.iter().position(|server| *server == old.data)
            {
                servers.remove(index);
                changed = true;
            }
        }
        if changed {
            write_servers(&path, &servers).await?;
        }
    }
    replace_modpack_servers(metadata, Vec::new(), state).await
}

async fn replace_modpack_servers(
    metadata: &InstanceMetadata,
    servers: Vec<NbtCompound>,
    state: &State,
) -> crate::Result<()> {
    let mut local = servers
        .into_iter()
        .enumerate()
        .map(|(position, data)| LocalServer {
            id: Uuid::new_v4().to_string(),
            source: ServerSource::Modpack,
            excluded_synced_server_id: None,
            data,
            position: position as i64,
        })
        .collect::<Vec<_>>();
    let mut retained = load_local(&metadata.instance.id, state)
        .await?
        .into_iter()
        .filter(|server| server.source != ServerSource::Modpack)
        .collect::<Vec<_>>();
    for server in &mut retained {
        server.position = local.len() as i64;
        local.push(server.clone());
    }
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    write_local_rows(&mut tx, &metadata.instance.id, &local).await?;
    let version_id = modpack_version_id(&metadata.link);
    sqlx::query!(
        "
		INSERT INTO instance_server_pack_state (instance_id, version_id)
		VALUES (?, ?)
		ON CONFLICT(instance_id) DO UPDATE SET
			version_id = excluded.version_id
		",
        metadata.instance.id,
        version_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn pack_state_matches_link(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<bool> {
    let row = sqlx::query!(
        "
		SELECT version_id
		FROM instance_server_pack_state
		WHERE instance_id = ?
		",
        metadata.instance.id,
    )
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.is_some_and(|row| {
        row.version_id.as_deref() == modpack_version_id(&metadata.link)
    }))
}

pub(super) async fn pack_state_exists(
    instance_id: &str,
    state: &State,
) -> crate::Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"
		SELECT EXISTS(
			SELECT 1 FROM instance_server_pack_state WHERE instance_id = ?
		) AS "exists!: bool"
		"#,
        instance_id,
    )
    .fetch_one(&state.pool)
    .await?)
}

pub(super) async fn reconstruct_modpack_servers(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    if is_server_linked_shared_instance(metadata) {
        return discard_modpack_servers_for_instance(metadata, state).await;
    }
    let version_id =
        modpack_version_id(&metadata.link).ok_or(ErrorKind::InputError(
            "this modpack does not have a recoverable Modrinth version"
                .to_string(),
        ))?;
    let version = CachedEntry::get_version(
        version_id,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?
    .ok_or(ErrorKind::InputError(format!(
        "modpack version {version_id} could not be found"
    )))?;
    let primary_file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .ok_or(ErrorKind::InputError(format!(
            "modpack version {version_id} has no downloadable file"
        )))?;
    let download_meta = DownloadMeta {
        reason: DownloadReason::Modpack,
        game_version: metadata.applied_content_set.game_version.clone(),
        loader: metadata.applied_content_set.loader.as_str().to_string(),
        dependent_on: Some(version_id.to_string()),
    };
    let mrpack = fetch_mirrors(
        &[&primary_file.url],
        primary_file.hashes.get("sha1").map(String::as_str),
        Some(&download_meta),
        None,
        &state.api_semaphore,
        &state.pool,
    )
    .await?;
    let servers = tokio::task::spawn_blocking(move || -> crate::Result<_> {
        let mut archive = zip::ZipArchive::new(Cursor::new(mrpack))?;
        let mut selected = None;
        'paths: for path in MODPACK_SERVER_PATHS {
            for prefix in ["client-overrides", "overrides"] {
                let filename = format!("{prefix}/{path}");
                for index in (0..archive.len()).rev() {
                    if archive
                        .by_index_raw(index)?
                        .name()
                        .is_ok_and(|name| name == filename)
                    {
                        selected = Some(index);
                        break 'paths;
                    }
                }
            }
        }
        if let Some(index) = selected {
            let mut entry = BufReader::new(archive.by_index(index)?);
            let root = read_nbt(&mut entry)?;
            // ZIP verifies the checksum at EOF, after the last NBT tag.
            std::io::copy(&mut entry, &mut std::io::sink())?;
            servers_from_root(root)
        } else {
            Ok(Vec::new())
        }
    })
    .await??;
    replace_modpack_servers(metadata, servers, state).await
}

fn is_server_linked_shared_instance(metadata: &InstanceMetadata) -> bool {
    matches!(&metadata.link, InstanceLink::SharedInstance { .. })
        && metadata
            .shared_instance
            .as_ref()
            .is_some_and(|attachment| attachment.server_manager_name.is_some())
}

pub(super) fn is_modpack_link(link: &InstanceLink) -> bool {
    matches!(
        link,
        InstanceLink::ModrinthModpack { .. }
            | InstanceLink::ImportedModpack { .. }
            | InstanceLink::SharedInstance { .. }
    )
}

fn modpack_version_id(link: &InstanceLink) -> Option<&str> {
    match link {
        InstanceLink::ModrinthModpack { version_id, .. } => Some(version_id),
        InstanceLink::ServerProjectModpack {
            content_version_id, ..
        } => Some(content_version_id),
        InstanceLink::ImportedModpack {
            version_id: Some(version_id),
            ..
        } => Some(version_id),
        InstanceLink::SharedInstance {
            modpack_version_id: Some(version_id),
            ..
        } => Some(version_id),
        _ => None,
    }
}
