use crate::ErrorKind;
use crate::state::instances::adapters::sqlite::instance_rows;
use crate::state::{DirectoryInfo, State};
use crate::util::io;
use anyhow::{Context, bail};
use sqlx::SqlitePool;
use std::io::ErrorKind as IoErrorKind;
use std::path::Path;
use uuid::Uuid;

/// The instance row determines whether the directory rename committed.
pub(crate) async fn recover_pending_deletions(
    directories: &DirectoryInfo,
    pool: &SqlitePool,
) -> crate::Result<()> {
    let mut entries =
        match io::read_dir(directories.pending_deletions_dir()).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == IoErrorKind::NotFound => {
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };
    while let Some(entry) = entries.next_entry().await? {
        if !entry.file_type().await?.is_dir()
            || Uuid::parse_str(&entry.file_name().to_string_lossy()).is_err()
        {
            continue;
        }
        let pending = entry.path();
        let files = pending.join("files");
        if io::symlink_metadata_if_exists(&files).await?.is_some() {
            let id_path = pending.join("instance_id");
            let id =
                io::read_batch(move |fs| fs.read_to_string(&id_path)).await?;
            if let Some(instance) =
                instance_rows::get_instance_by_id(&id, pool).await?
            {
                let path = directories.instances_dir().join(instance.path);
                io::rename_noreplace(&files, &path).await.with_context(|| {
                    format!(
                        "Cannot restore instance {id} from {} to {}. Resolve any conflict before restarting the app",
                        files.display(),
                        path.display()
                    )
                })?;
            }
        }
        clean_pending_deletion(&pending).await;
    }
    Ok(())
}

async fn clean_pending_deletion(pending: &Path) {
    if let Err(error) = io::remove_discarded(pending.join("files")).await
        && error.kind() != IoErrorKind::NotFound
    {
        tracing::warn!(path = %pending.display(), %error, "Failed to clean up deleted instance");
        return;
    }
    if let Err(error) = io::remove_discarded(pending.to_owned()).await {
        tracing::warn!(path = %pending.display(), %error, "Failed to clear pending deletion");
    }
}

pub(crate) async fn remove_instance(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let _options = state.synced_options.lock().await;
    let _content = state.instance_locks.lock_content(instance_id).await;
    let _files = state.content_store.files_lock.lock().await;
    let _lease = state.content_store.lease().await;
    let instance = instance_rows::get_instance_by_id(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    if crate::state::instance_has_running_process(instance_id, state).await? {
        bail!(ErrorKind::InputError(
            "stop this instance before removing it".to_string(),
        ));
    }
    state.content_store.recover(Some(instance_id)).await?;
    let path = state.directories.instances_dir().join(&instance.path);
    let pending = state
        .directories
        .pending_deletions_dir()
        .join(Uuid::new_v4().to_string());
    let files = pending.join("files");
    let exists = io::symlink_metadata_if_exists(&path).await?.is_some();
    if exists {
        io::write_atomic(&pending.join("instance_id"), instance_id.to_owned())
            .await?;
        io::rename_noreplace(&path, &files).await?;
    }
    if let Err(error) =
        instance_rows::delete_instance_by_id(instance_id, &state.pool).await
    {
        if exists {
            io::rename_noreplace(&files, &path).await.with_context(|| {
                format!(
                    "Failed to restore {} after deletion failed: {error}",
                    pending.display()
                )
            })?;
            clean_pending_deletion(&pending).await;
        }
        return Err(error);
    }

    super::super::watcher::unwatch_instance_folder(
        &instance.id,
        &instance.path,
        &state.file_watcher,
        &state.directories,
    )
    .await;

    if let Err(error) = crate::api::instance::remove_generated_instance_files(
        instance_id,
        state,
    )
    .await
    {
        tracing::warn!(%instance_id, %error, "Failed to clean up generated instance files");
    }
    if exists {
        clean_pending_deletion(&pending).await;
    }
    Ok(())
}
