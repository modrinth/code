use super::operations::validate_pack;
use super::{PackLibrary, SyncedPack};
use crate::ErrorKind;
use crate::state::content_store::{
    ReadableContent, StoredFileHandle, content_file_path, validate_digest,
    validate_instance_path, validate_relative,
};
use crate::state::instances::adapters::sqlite::{content_rows, instance_rows};
use crate::state::{CachedEntry, ProjectType, State};
use crate::util::io;
use anyhow::bail;
use std::io::ErrorKind as IoErrorKind;
use std::path::PathBuf;
use std::slice::from_ref;
use std::sync::atomic::Ordering;

fn directory(state: &State) -> PathBuf {
    state.directories.synced_options_dir().join("packs")
}

pub(super) async fn read_library(state: &State) -> crate::Result<PackLibrary> {
    match io::read(directory(state).join("packs.json")).await {
        Ok(bytes) => {
            let mut library: PackLibrary = serde_json::from_slice(&bytes)?;

            for pack in library.packs.values_mut() {
                pack.item.file_name = pack
                    .item
                    .file_name
                    .trim_end_matches(".disabled")
                    .to_string();

                pack.item.file_path = pack
                    .item
                    .file_path
                    .trim_end_matches(".disabled")
                    .to_string();
            }

            for placements in library.instances.values_mut() {
                for placement in placements.values_mut() {
                    placement.path = placement
                        .path
                        .trim_end_matches(".disabled")
                        .to_string();

                    if let Some(path) =
                        &mut placement.resource_pack_selection_path
                    {
                        *path = path.trim_end_matches(".disabled").to_string();
                    }
                }
            }

            Ok(library)
        }
        Err(error) if error.kind() == IoErrorKind::NotFound => {
            Ok(PackLibrary::default())
        }
        Err(error) => Err(error.into()),
    }
}

pub(super) async fn write_library(
    library: &PackLibrary,
    state: &State,
) -> crate::Result<()> {
    let _lease = state.content_store.lease().await;
    let previous = read_library(state).await?;
    let mut renamed = false;

    let result: crate::Result<()> = async {
        let mut library = library.clone();

        for (id, pack) in &mut library.packs {
            let deferred = previous.packs.get(id).is_some_and(|previous| {
                previous.sha1 == pack.sha1
                    && previous.blob_sha512 == pack.blob_sha512
                    && (pack.migration_error.is_some()
                        || previous.blob_sha512.is_none())
            });

            let stored_file = match state.content_store.lookup(
                pack.blob_sha512.as_deref(),
                Some(pack.item.size),
            ).await {
                Ok(Some(stored_file)) => stored_file,
                Ok(None) | Err(_) if deferred => continue,
                Ok(None) => bail!(ErrorKind::InputError(
                    "a synced pack needs repair or re-import before its library can be saved".to_string(),
                )),
                Err(error) => return Err(error),
            };

            pack.blob_sha512 = Some(stored_file.metadata.sha512.clone());
            pack.migration_error = None;

            state.content_store.retain(
                "synced-pack",
                id,
                from_ref(&stored_file.metadata.sha512),
            ).await?;
        }

        let parent = directory(state);
        io::create_dir_all(&parent).await?;
        let destination = parent.join("packs.json");
        let bytes = serde_json::to_vec(&library)?;

        if !io::read(&destination).await.is_ok_and(|current| current == bytes) {
            io::TempWriter::new(Some(&parent))
                .await?
                .write(&bytes)
                .await?
                .finish_at(&destination)
                .await?;

            renamed = true;

            state.synced_options.packs.revision
                .fetch_add(1, Ordering::Release);
        }

        io::sync_directory(&parent).await?;

        for id in previous.packs.keys().filter(|id| !library.packs.contains_key(*id)) {
            state.content_store.release("synced-pack", id).await?;
        }

        for (id, pack) in &library.packs {
            if let Some(hash) = &pack.blob_sha512
                && pack.migration_error.is_none()
            {
                state.content_store.replace_retained(
                    "synced-pack", id, from_ref(hash),
                ).await?;

                state.content_store.release("synced-cache", hash).await?;
            }
        }

        Ok(())
    }.await;

    if result.is_err() {
        let repair: crate::Result<()> = async {
            // Keep both versions retained until the renamed library is durable.
            if renamed {
                io::sync_directory(&directory(state)).await?;
            }

            let durable = read_library(state).await?;

            for id in previous.packs.keys().chain(library.packs.keys()) {
                let hashes = durable
                    .packs
                    .get(id)
                    .and_then(|pack| pack.blob_sha512.clone())
                    .into_iter()
                    .collect::<Vec<_>>();

                state
                    .content_store
                    .replace_retained("synced-pack", id, &hashes)
                    .await?;
            }

            Ok(())
        }
        .await;

        if let Err(error) = repair {
            tracing::warn!(%error, "Synced pack retention will be reconciled on the next migration");
        }
    }

    result
}

pub(super) async fn cache_pack(
    source: ReadableContent,
    project_type: ProjectType,
    state: &State,
) -> crate::Result<(String, String, u64)> {
    let stored_file = match source {
        ReadableContent::Stored(file) => {
            validate_pack(&file.path, project_type).await?;
            file
        }
        ReadableContent::Local(path) => {
            let staged = state.content_store.stage_file(&path).await?;
            validate_pack(&staged.file, project_type).await?;
            state.content_store.save_staged_file(staged, &[]).await?
        }
    };

    state
        .content_store
        .retain(
            "synced-cache",
            &stored_file.metadata.sha512,
            from_ref(&stored_file.metadata.sha512),
        )
        .await?;

    Ok((
        stored_file.sha1().await?.to_owned(),
        stored_file.metadata.sha512,
        stored_file.metadata.size as u64,
    ))
}

pub(super) async fn read_stored_file(
    pack: &SyncedPack,
    state: &State,
) -> crate::Result<StoredFileHandle> {
    if let Some(stored_file) = state
        .content_store
        .lookup(pack.blob_sha512.as_deref(), Some(pack.item.size))
        .await?
    {
        return Ok(stored_file);
    }
    let library = read_library(state).await?;
    let id = library
        .packs
        .iter()
        .find(|(_, candidate)| candidate.sha1 == pack.sha1)
        .map(|(id, _)| id.as_str());
    match recover_legacy_pack(id, pack, &library, state).await {
        Ok(stored_file) => return Ok(stored_file),
        Err(error) => {
            tracing::debug!("Local synced-pack recovery deferred: {error}")
        }
    }
    let version = pack.item.version.as_ref().ok_or(ErrorKind::InputError(
        "the synced pack is missing or damaged; repair or re-import it"
            .to_string(),
    ))?;
    let version = CachedEntry::get_version(
        &version.id,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?
    .ok_or(ErrorKind::InputError(
        "the synced pack's original version is unavailable; re-import it"
            .to_string(),
    ))?;
    let file = version
        .files
        .iter()
        .find(|file| match &pack.blob_sha512 {
            Some(hash) => file.hashes.get("sha512") == Some(hash),
            None => file.hashes.get("sha1") == Some(&pack.sha1),
        })
        .ok_or(ErrorKind::InputError(
            "the synced pack's original file is unavailable; re-import it"
                .to_string(),
        ))?;
    state
        .content_store
        .require_staging_space(u64::from(file.size))?;
    Ok(state
        .content_store
        .get_or_download_file(
            &[file.url.as_str()],
            file.hashes.get("sha512").map(String::as_str),
            Some(u64::from(file.size)),
            None,
            &state.fetch_semaphore,
            None,
        )
        .await?
        .stored_file)
}

pub(crate) async fn migrate_store(state: &State) -> crate::Result<()> {
    let ids = {
        let _guard = state.synced_options.lock().await;
        read_library(state)
            .await?
            .packs
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    for id in ids {
        let snapshot = {
            let _guard = state.synced_options.lock().await;
            read_library(state).await?
        };
        let Some(expected) = snapshot.packs.get(&id) else {
            continue;
        };
        let recovered =
            recover_legacy_pack(Some(&id), expected, &snapshot, state).await;
        let _guard = state.synced_options.lock().await;
        let mut library = read_library(state).await?;
        let Some(previous) = library.packs.get(&id).cloned() else {
            continue;
        };
        if previous.sha1 != expected.sha1
            || previous.blob_sha512 != expected.blob_sha512
        {
            continue;
        }
        let mut pack = previous.clone();
        match &recovered {
            Ok(stored_file) => {
                pack.blob_sha512 = Some(stored_file.metadata.sha512.clone());
                pack.item.size = stored_file.metadata.size as u64;
                pack.migration_error = None;
            }
            Err(error) => {
                pack.migration_error = Some(error.to_string());
                tracing::warn!(pack_id = %id, "Synced pack migration deferred: {error}");
            }
        }
        let mut changed = pack.blob_sha512 != previous.blob_sha512
            || pack.item.size != previous.item.size
            || pack.migration_error != previous.migration_error;
        for placements in library.instances.values_mut() {
            if let Some(placement) = placements.get_mut(&id)
                && (pack.migration_error.is_some()
                    || placement.error == previous.migration_error)
            {
                changed |= placement.error != pack.migration_error;
                placement.error.clone_from(&pack.migration_error);
            }
        }
        library.packs.insert(id, pack);
        if changed {
            write_library(&library, state).await?;
        }
    }

    let cache_complete = cleanup_legacy_cache(state).await?;
    let _guard = state.synced_options.lock().await;

    if io::exists(directory(state)).await? {
        io::sync_directory(&directory(state)).await?;
    }

    let library = read_library(state).await?;

    for owner in
        crate::state::content_store::retained_owners(&state.pool, "synced-pack")
            .await?
    {
        let hashes = library
            .packs
            .get(&owner)
            .and_then(|pack| pack.blob_sha512.clone())
            .into_iter()
            .collect::<Vec<_>>();
        state
            .content_store
            .replace_retained("synced-pack", &owner, &hashes)
            .await?;
    }
    for owner in crate::state::content_store::retained_owners(
        &state.pool,
        "synced-cache",
    )
    .await?
    {
        if !library
            .packs
            .values()
            .any(|pack| pack.blob_sha512.as_deref() == Some(owner.as_str()))
        {
            state.content_store.release("synced-cache", &owner).await?;
        }
    }
    let complete = cache_complete
        && library.packs.values().all(|pack| {
            pack.blob_sha512.is_some() && pack.migration_error.is_none()
        });
    crate::state::content_store::set_setting(
        &state.pool,
        "store_synced_packs_migrated",
        if complete { "1" } else { "0" },
    )
    .await?;
    Ok(())
}

async fn recover_legacy_pack(
    id: Option<&str>,
    pack: &SyncedPack,
    library: &PackLibrary,
    state: &State,
) -> crate::Result<StoredFileHandle> {
    validate_digest(&pack.sha1, 40)?;
    if let Some(stored_file) = state
        .content_store
        .lookup(pack.blob_sha512.as_deref(), Some(pack.item.size))
        .await?
    {
        return Ok(stored_file);
    }
    let legacy = directory(state).join("files").join(&pack.sha1);
    if let Some(stored_file) =
        import_matching_pack(&legacy, pack, state).await?
    {
        return Ok(stored_file);
    }
    for instance in instance_rows::list_instances(&state.pool).await? {
        validate_instance_path(&instance.path)?;
        let base = state.directories.instances_dir().join(&instance.path);
        if let Some(placement) = library
            .instances
            .get(&instance.id)
            .and_then(|placements| id.and_then(|id| placements.get(id)))
            && !placement.path.is_empty()
            && validate_relative(&placement.path).is_ok()
        {
            let source =
                base.join(crate::state::content_store::file_path_on_disk(
                    &placement.path,
                    placement.enabled,
                ));
            if let Some(stored_file) =
                import_matching_pack(&source, pack, state).await?
            {
                return Ok(stored_file);
            }
        }
        for file in
            content_rows::get_instance_files(&instance.id, &state.pool).await?
        {
            if file.sha1 == pack.sha1
                && validate_relative(&file.relative_path).is_ok()
                && let Some(stored_file) = import_matching_pack(
                    &base.join(content_file_path(&file)),
                    pack,
                    state,
                )
                .await?
            {
                return Ok(stored_file);
            }
        }
    }
    bail!(ErrorKind::InputError(format!(
        "synced pack {} is missing or damaged; restore or re-import it to finish migration",
        pack.item.file_name
    )))
}

async fn import_matching_pack(
    source: &std::path::Path,
    pack: &SyncedPack,
    state: &State,
) -> crate::Result<Option<StoredFileHandle>> {
    let Ok(io::FileHashes { sha512, .. }) = io::hash_file(source).await else {
        return Ok(None);
    };

    let matches = match &pack.blob_sha512 {
        Some(expected) => expected == &sha512,
        None => io::sha1_file(source).await?.1 == pack.sha1,
    };

    if !matches {
        return Ok(None);
    }

    let stored_file = state.content_store.store_file(source).await?;

    if stored_file.metadata.sha512 != sha512 {
        bail!(ErrorKind::InputError(
            "the synced pack changed while it was being migrated; retry after closing the instance"
                .to_string(),
        ));
    }

    Ok(Some(stored_file))
}

async fn cleanup_legacy_cache(state: &State) -> crate::Result<bool> {
    let legacy = directory(state).join("files");

    if !io::exists(&legacy).await? {
        return Ok(true);
    }

    let mut complete = true;
    let mut entries = io::read_dir(&legacy).await?;

    while let Some(entry) = entries.next_entry().await? {
        let _guard = state.synced_options.lock().await;
        let library = read_library(state).await?;

        if !entry.file_type().await?.is_file() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().into_owned();

        if validate_digest(&name, 40).is_err() {
            continue;
        }

        if library.packs.values().any(|pack| {
            pack.sha1 == name
                && (pack.migration_error.is_some()
                    || pack.blob_sha512.is_none())
        }) {
            complete = false;

            continue;
        }

        let result: crate::Result<()> = async {
            if io::sha1_file(entry.path()).await?.1 != name {
                let quarantine = directory(state).join("quarantine");
                let path = entry.path();
                let target =
                    quarantine.join(format!("{name}-{}", uuid::Uuid::new_v4()));

                io::commit(|fs| {
                    fs.create_dir_all(&quarantine)?;
                    fs.rename_noreplace(&path, &target)
                })
                .await?;
            } else {
                state.content_store.store_file(&entry.path()).await?;

                io::remove_file(entry.path()).await?;
            }

            Ok(())
        }
        .await;

        if let Err(error) = result {
            complete = false;
            tracing::warn!(path = %entry.path().display(), "Preserving legacy cache file for a later retry: {error}");
        }
    }

    if io::read_dir(&legacy).await?.next_entry().await?.is_none() {
        io::remove_dir(&legacy).await?;
    }

    Ok(complete)
}
