use crate::ErrorKind;
use crate::event::{InstancePayloadType, emit::emit_instance};
use crate::state::State;
use crate::state::instances::adapters::sqlite::instance_rows;
use crate::util::io;
use anyhow::{Context, bail};
use sqlx::{Executor, Sqlite, SqlitePool};
use std::path::{Path, PathBuf};

use super::super::watcher::{unwatch_instance_folder, watch_instance_folder};
use super::trash_snapshot;

pub(crate) enum InstanceRemoval {
    Trash,
    Permanent,
}

pub(crate) async fn remove_instance(
    instance_id: &str,
    removal: InstanceRemoval,
    state: &State,
) -> crate::Result<()> {
    let _synced_options_lock = state.synced_options.lock().await;
    let instance = instance_rows::get_instance_by_id(instance_id, &state.pool)
        .await?
        .ok_or(crate::ErrorKind::InputError("unknown instance".to_string()))?;
    let _content_lock = state.instance_locks.lock_content(instance_id).await;
    let _screenshots_lock =
        state.instance_locks.lock_screenshots(instance_id).await;
    let _store_lock = state.content_store.files_lock.lock().await;
    let _store_lease = state.content_store.lease().await;
    if crate::state::instance_has_running_process(instance_id, state).await? {
        bail!(ErrorKind::InputError(
            "stop this instance before removing it".to_string(),
        ));
    }
    state.content_store.recover(Some(instance_id)).await?;

    let path = state.directories.instances_dir().join(&instance.path);
    let folder_exists = tokio::fs::try_exists(&path).await?;
    let trash_nonce =
        if folder_exists && matches!(removal, InstanceRemoval::Trash) {
            crate::api::instance::preserve_generated_instance_files(
                instance_id,
                &path,
                &state.directories.synced_options_dir(),
            )
            .await?;
            Some(
                super::restore_trashed_instance::save_trash_record(
                    instance_id,
                    &path,
                    state,
                )
                .await?,
            )
        } else {
            None
        };
    let trash_nonce = trash_nonce.as_ref().map(|nonce| nonce.as_slice());
    if let Err(error) =
        record_pending_removal(instance_id, trash_nonce, &state.pool).await
    {
        discard_snapshot(&path, trash_nonce).await;
        return Err(error);
    }

    let was_watched = unwatch_instance_folder(
        &instance.id,
        &instance.path,
        &state.file_watcher,
        &state.directories,
    )
    .await;
    if folder_exists {
        let result = match removal {
            InstanceRemoval::Trash => move_to_trash(path.clone()).await,
            InstanceRemoval::Permanent => {
                io::remove_dir_all(&path).await.map_err(Into::into)
            }
        };
        if let Err(error) = result {
            if tokio::fs::try_exists(&path).await.unwrap_or(false) {
                if let Err(error) =
                    clear_pending_removal(instance_id, &state.pool).await
                {
                    tracing::warn!(
                        "Failed to clear pending removal for {instance_id}: {error:#}"
                    );
                }
                discard_snapshot(&path, trash_nonce).await;
                if was_watched {
                    watch_instance_folder(
                        &instance.id,
                        &instance.path,
                        &state.file_watcher,
                        &state.directories,
                    )
                    .await;
                }
            }
            return Err(error);
        }
    }

    delete_instance_and_schedule_cleanup(&instance.id, &state.pool).await?;
    state.instance_locks.remove(&instance.id);
    if let Err(error) = complete_generated_file_cleanup(
        &instance.id,
        &state.directories.synced_options_dir(),
        &state.pool,
    )
    .await
    {
        tracing::warn!(
            "Generated file cleanup for {} deferred: {error:#}",
            instance.id,
        );
    }
    Ok(())
}

async fn move_to_trash(path: PathBuf) -> crate::Result<()> {
    tokio::task::spawn_blocking(move || move_to_system_trash(&path))
        .await
        .context(ErrorKind::InstanceTrashFailed)?
        .context(ErrorKind::InstanceTrashFailed)
}

/// GIO's local Trash uses a rename and reports an error when the volume
/// cannot recycle the folder.
#[cfg(target_os = "linux")]
fn move_to_system_trash(path: &Path) -> anyhow::Result<()> {
    use gio::prelude::FileExt;

    gio::File::for_path(path).trash(gio::Cancellable::NONE)?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn move_to_system_trash(path: &Path) -> anyhow::Result<()> {
    let context = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    let context = {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};

        let mut context = context;
        context.set_delete_method(DeleteMethod::NsFileManager);
        context
    };
    context.delete(path)?;
    Ok(())
}

async fn delete_instance_and_schedule_cleanup(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    instance_rows::delete_instance_by_id(instance_id, &mut *tx).await?;
    crate::state::hidden_instances::forget_instance(instance_id, &mut *tx)
        .await?;
    sqlx::query!(
        "INSERT OR IGNORE INTO pending_instance_file_cleanup (instance_id) VALUES (?)",
        instance_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn record_pending_removal(
    instance_id: &str,
    trash_nonce: Option<&[u8]>,
    pool: &SqlitePool,
) -> crate::Result<()> {
    sqlx::query!(
        "
        INSERT INTO pending_instance_removals (instance_id, trash_nonce)
        VALUES (?, ?)
        ON CONFLICT (instance_id) DO UPDATE SET trash_nonce = excluded.trash_nonce
        ",
        instance_id,
        trash_nonce,
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn clear_pending_removal(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<()> {
    sqlx::query!(
        "DELETE FROM pending_instance_removals WHERE instance_id = ?",
        instance_id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn discard_snapshot(folder: &Path, nonce: Option<&[u8]>) {
    if let Some(nonce) = nonce
        && let Err(error) = trash_snapshot::discard(folder, nonce).await
    {
        tracing::warn!(
            "Failed to clear instance recovery file in {}: {error:#}",
            folder.display()
        );
    }
}

async fn reconcile_pending_removal(
    instance_id: &str,
    folder: &Path,
    trash_nonce: Option<&[u8]>,
    pool: &SqlitePool,
) -> crate::Result<bool> {
    if tokio::fs::try_exists(folder).await? {
        clear_pending_removal(instance_id, pool).await?;
        discard_snapshot(folder, trash_nonce).await;
        return Ok(false);
    }
    delete_instance_and_schedule_cleanup(instance_id, pool).await?;
    Ok(true)
}

pub(crate) async fn recover_pending_instance_removals(
    state: &State,
) -> crate::Result<()> {
    let Some(_guard) = state.synced_options.try_lock() else {
        return Ok(());
    };
    let pending = sqlx::query!(
        "
        SELECT removals.instance_id, instances.path, removals.trash_nonce
        FROM pending_instance_removals removals
        INNER JOIN instances ON instances.id = removals.instance_id
        ",
    )
    .fetch_all(&state.pool)
    .await?;
    if pending.is_empty() {
        return Ok(());
    }
    let root = state.directories.instances_dir();
    if !tokio::fs::try_exists(&root).await? {
        return Ok(());
    }
    for removal in pending {
        let instance_id = &removal.instance_id;
        match reconcile_pending_removal(
            instance_id,
            &root.join(&removal.path),
            removal.trash_nonce.as_deref(),
            &state.pool,
        )
        .await
        {
            Ok(true) => {
                state.instance_locks.remove(instance_id);
                if let Err(error) =
                    emit_instance(instance_id, InstancePayloadType::Removed)
                        .await
                {
                    tracing::warn!(
                        "Failed to emit recovered removal for {instance_id}: {error:#}"
                    );
                }
            }
            Ok(false) => {
                watch_instance_folder(
                    instance_id,
                    &removal.path,
                    &state.file_watcher,
                    &state.directories,
                )
                .await;
            }
            Err(error) => {
                tracing::warn!(
                    "Instance removal for {instance_id} deferred: {error:#}"
                );
            }
        }
    }
    Ok(())
}

pub(super) async fn clear_generated_file_cleanup(
    instance_id: &str,
    exec: impl Executor<'_, Database = Sqlite>,
) -> crate::Result<()> {
    sqlx::query!(
        "DELETE FROM pending_instance_file_cleanup WHERE instance_id = ?",
        instance_id,
    )
    .execute(exec)
    .await?;
    Ok(())
}

async fn complete_generated_file_cleanup(
    instance_id: &str,
    synced_dir: &Path,
    pool: &SqlitePool,
) -> crate::Result<()> {
    if instance_rows::get_instance_by_id(instance_id, pool)
        .await?
        .is_none()
    {
        crate::api::instance::remove_generated_instance_files(
            instance_id,
            synced_dir,
        )
        .await?;
    }
    clear_generated_file_cleanup(instance_id, pool).await
}

pub(crate) async fn retry_generated_file_cleanup(
    state: &State,
) -> crate::Result<()> {
    let _guard = state.synced_options.lock().await;
    let pending = sqlx::query_scalar!(
        "SELECT instance_id FROM pending_instance_file_cleanup"
    )
    .fetch_all(&state.pool)
    .await?;
    let synced_dir = state.directories.synced_options_dir();
    for instance_id in pending {
        if let Err(error) = complete_generated_file_cleanup(
            &instance_id,
            &synced_dir,
            &state.pool,
        )
        .await
        {
            tracing::warn!(
                "Generated file cleanup for {instance_id} deferred: {error:#}"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_trash_failure_preserves_instance_files() -> anyhow::Result<()> {
        const TEST_ROOT: &str = "MODRINTH_LINUX_TRASH_TEST_ROOT";
        if let Some(root) = std::env::var_os(TEST_ROOT) {
            let folder = PathBuf::from(root).join("instance");
            std::fs::create_dir(&folder)?;
            let world = folder.join("level.dat");
            std::fs::write(&world, b"saved world")?;
            assert!(move_to_system_trash(&folder).is_err());
            assert_eq!(std::fs::read(world)?, b"saved world");
            return Ok(());
        }

        let scratch = tempfile::tempdir()?;
        let unavailable_data_dir = scratch.path().join("unavailable-data-dir");
        std::fs::write(&unavailable_data_dir, [])?;
        let (_, module) = module_path!().split_once("::").unwrap();
        let test_name =
            format!("{module}::linux_trash_failure_preserves_instance_files");
        let output = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", &test_name, "--nocapture"])
            .env(TEST_ROOT, scratch.path())
            .env("HOME", scratch.path())
            .env("XDG_DATA_HOME", unavailable_data_dir)
            .env("GIO_USE_VFS", "local")
            .output()?;
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(scratch.path().join("instance/level.dat").is_file());
        Ok(())
    }

    #[tokio::test]
    async fn resumes_removal_after_folder_move_and_database_failure()
    -> crate::Result<()> {
        let (pool, instance_id) = instance_for_removal().await?;
        let scratch = tempfile::tempdir()?;
        let folder = scratch.path().join("Example");
        io::create_dir_all(&folder).await?;
        let nonce =
            trash_snapshot::write(&folder, b"saved details", &pool).await?;

        record_pending_removal(instance_id, Some(&nonce), &pool).await?;
        assert!(
            !reconcile_pending_removal(
                instance_id,
                &folder,
                Some(&nonce),
                &pool
            )
            .await?
        );
        assert!(
            instance_rows::get_instance_by_id(instance_id, &pool)
                .await?
                .is_some()
        );
        assert!(!folder.join(trash_snapshot::FILE_NAME).exists());

        let nonce =
            trash_snapshot::write(&folder, b"saved details", &pool).await?;
        record_pending_removal(instance_id, Some(&nonce), &pool).await?;
        let trashed = scratch.path().join("moved-folder");
        tokio::fs::rename(&folder, &trashed).await?;
        sqlx::query(
            "CREATE TRIGGER fail_cleanup BEFORE INSERT ON pending_instance_file_cleanup
             BEGIN SELECT RAISE(ABORT, 'simulated database failure'); END",
        )
        .execute(&pool)
        .await?;
        assert!(
            delete_instance_and_schedule_cleanup(instance_id, &pool)
                .await
                .is_err()
        );
        assert!(
            instance_rows::get_instance_by_id(instance_id, &pool)
                .await?
                .is_some()
        );
        let pending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pending_instance_removals",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(pending, 1);
        sqlx::query("DROP TRIGGER fail_cleanup")
            .execute(&pool)
            .await?;

        assert!(
            reconcile_pending_removal(
                instance_id,
                &folder,
                Some(&nonce),
                &pool
            )
            .await?
        );
        assert!(
            instance_rows::get_instance_by_id(instance_id, &pool)
                .await?
                .is_none()
        );
        let pending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pending_instance_removals",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(pending, 0);
        assert_eq!(
            trash_snapshot::read(&trashed, &pool).await?.0,
            b"saved details"
        );
        Ok(())
    }

    async fn instance_for_removal() -> crate::Result<(SqlitePool, &'static str)>
    {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::migrate!().run(&pool).await?;
        let instance_id = "local:test-instance";
        sqlx::query(
            "INSERT INTO instances (id, path, install_stage, launcher_feature_version, name, created, modified)
             VALUES (?, 'Example', 'installed', 'latest', 'Example', 0, 0)",
        )
        .bind(instance_id)
        .execute(&pool)
        .await?;
        Ok((pool, instance_id))
    }

    #[tokio::test]
    async fn failed_generated_file_cleanup_can_be_retried_after_removal()
    -> crate::Result<()> {
        let (pool, instance_id) = instance_for_removal().await?;
        let scratch = tempfile::tempdir()?;
        let generated =
            scratch.path().join("servers/generated/local_test-instance");
        io::create_dir_all(generated.parent().unwrap()).await?;
        io::write(&generated, b"temporarily blocks directory removal").await?;

        delete_instance_and_schedule_cleanup(instance_id, &pool).await?;
        assert!(
            instance_rows::get_instance_by_id(instance_id, &pool)
                .await?
                .is_none()
        );
        assert!(
            complete_generated_file_cleanup(instance_id, scratch.path(), &pool)
                .await
                .is_err()
        );
        let pending: Vec<String> = sqlx::query_scalar(
            "SELECT instance_id FROM pending_instance_file_cleanup",
        )
        .fetch_all(&pool)
        .await?;
        assert_eq!(pending, [instance_id]);

        tokio::fs::remove_file(&generated).await?;
        io::create_dir_all(&generated).await?;
        complete_generated_file_cleanup(instance_id, scratch.path(), &pool)
            .await?;
        assert!(!generated.exists());
        let pending: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pending_instance_file_cleanup",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(pending, 0);
        Ok(())
    }
}
