use crate::ErrorKind;
use crate::state::content_store::FileStorageKind;
use crate::state::content_store::model::InstancePathContent;
use crate::util::io;
use anyhow::bail;
use std::fs::{Metadata, set_permissions};
use std::io::{Error, ErrorKind as IoErrorKind, sink};
use std::path::{Path, PathBuf};
use tempfile::TempPath;
use tokio::fs;

fn destination_parent(target: &Path) -> crate::Result<&Path> {
    target.parent().ok_or_else(|| {
        ErrorKind::ContentStoreError("content destination has no parent".into())
            .into()
    })
}

pub(in crate::state::content_store) async fn move_instance_file(
    source: &Path,
    target: &Path,
) -> crate::Result<()> {
    let parent = destination_parent(target)?;
    io::commit(|fs| -> crate::Result<()> {
        if fs.symlink_metadata(source)?.is_dir() {
            bail!(ErrorKind::ContentStoreError(
                "refusing to move a directory as content".into()
            ));
        }

        fs.create_dir_all(parent)?;
        fs.rename_noreplace(source, target)?;
        Ok(())
    })
    .await?;
    if let Some(source_parent) = source.parent()
        && source_parent != parent
    {
        io::sync_directory(source_parent).await?;
    }
    io::sync_directory(parent).await
}

#[cfg(windows)]
pub(crate) fn link_unavailable(error: &Error) -> bool {
    matches!(
        error.kind(),
        IoErrorKind::PermissionDenied | IoErrorKind::Unsupported
    ) || cfg!(windows) && matches!(error.raw_os_error(), Some(1 | 50 | 1314))
}

pub(crate) async fn remove_instance_file(path: &Path) -> crate::Result<()> {
    io::commit(|fs| -> crate::Result<()> {
        let metadata = fs.symlink_metadata(path)?;

        if metadata.is_dir() {
            bail!(ErrorKind::ContentStoreError(
                "refusing to remove a directory as content".into()
            ));
        }

        #[cfg(windows)]
        if metadata.is_file() && metadata.permissions().readonly() {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::{
                FILE_READ_ATTRIBUTES, FILE_WRITE_ATTRIBUTES,
            };

            let file = std::fs::OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES.0 | FILE_WRITE_ATTRIBUTES.0)
                .open(path)?;

            let original = file.metadata()?.permissions();
            let mut writable = original.clone();

            writable.set_readonly(false);
            file.set_permissions(writable)?;

            let removed = fs.remove_file(path);
            file.set_permissions(original)?;

            removed?;
        } else {
            fs.remove_file(path)?;
        }

        #[cfg(not(windows))]
        fs.remove_file(path)?;

        Ok(())
    })
    .await?;
    if let Some(parent) = path.parent() {
        io::sync_directory(parent).await?;
    }
    Ok(())
}

pub(crate) async fn validate_parent_directories(
    root: &Path,
    path: &Path,
) -> crate::Result<()> {
    let (root, path) = (root.to_owned(), path.to_owned());

    io::read_batch(move |fs| check_parents(fs, &root, &path)).await
}

pub(in crate::state::content_store) async fn object_metadata(
    root: &Path,
    path: &Path,
) -> crate::Result<Option<Metadata>> {
    let (root, path) = (root.to_owned(), path.to_owned());

    io::read_batch(move |fs| {
        check_parents(fs, &root, &path)?;

        Ok(fs.symlink_metadata_if_exists(&path)?)
    })
    .await
}

fn check_parents(
    fs: &io::ReadIo,
    root: &Path,
    path: &Path,
) -> crate::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        ErrorKind::ContentStoreError("invalid content path".into())
    })?;

    let mut current = root.to_path_buf();

    for component in parent.strip_prefix(root)?.components() {
        current.push(component);

        if let Some(metadata) = fs.symlink_metadata_if_exists(&current)?
            && !metadata.is_dir()
        {
            bail!(ErrorKind::ContentStoreError(
                "managed content directories must not be symbolic links or files"
                    .into(),
            ));
        }
    }

    Ok(())
}

pub(in crate::state::content_store) fn require_staging_space(
    staging: &Path,
    size: u64,
) -> crate::Result<()> {
    if fs4::available_space(staging)? < size.saturating_add(64 * 1024 * 1024) {
        bail!(Error::new(
            IoErrorKind::StorageFull,
            "there is not enough space to import this file into the shared content store",
        ));
    }

    Ok(())
}

pub(in crate::state::content_store) fn stage_file(
    fs: &io::WriteIo,
    staging: &Path,
    source: &Path,
) -> crate::Result<io::StagedFile> {
    let mut input_file = fs.open(source)?;
    let before = input_file.metadata()?;

    if !before.is_file() {
        bail!(ErrorKind::ContentStoreError(
            "only regular content files can be stored".into()
        ));
    }

    require_staging_space(staging, before.len())?;

    let output = fs.temporary_file_in(staging)?;
    let staged =
        io::StagedFile::copy_from(&mut input_file, output, None)?.sync()?;

    let after = input_file.metadata()?;

    if before.len() != after.len()
        || before.modified()? != after.modified()?
        || staged.size != after.len()
    {
        bail!(ErrorKind::ContentStoreError(
            "content changed while it was being imported; try again after closing the instance"
                .into(),
        ));
    }

    Ok(staged)
}

pub(crate) async fn create_instance_file(
    source: &Path,
    target: &Path,
) -> crate::Result<FileStorageKind> {
    let parent = destination_parent(target)?;
    io::commit(|fs| -> crate::Result<_> {
        if fs.symlink_metadata_if_exists(target)?.is_some() {
            bail!(ErrorKind::ContentStoreError(
                "content destination already exists".into()
            ));
        }
        fs.create_dir_all(parent)?;
        Ok(())
    })
    .await?;

    let source = source.to_owned();
    let directory = parent.to_owned();
    let temporary =
        io::write_batch(move |fs| fs.temporary_copy(&source, &directory))
            .await?;
    io::persist(temporary, target, true).await?;
    io::sync_directory(parent).await?;

    Ok(FileStorageKind::Copy)
}

pub(in crate::state::content_store) async fn inspect_instance_path(
    path: &Path,
) -> crate::Result<InstancePathContent> {
    let path = path.to_owned();

    io::read_batch(move |fs| {
        Ok(match fs.symlink_metadata_if_exists(&path)? {
            None => InstancePathContent::Missing,
            Some(metadata) if metadata.is_file() => {
                let hashes = io::copy_sha512(fs.open(&path)?, sink(), |_| {})?;

                InstancePathContent::File(hashes.sha512)
            }
            Some(_) => InstancePathContent::Conflict,
        })
    })
    .await
}

pub(in crate::state::content_store) async fn quarantine_file(
    root: &Path,
    path: &Path,
    sha512: &str,
) -> crate::Result<()> {
    let quarantine = root.join("quarantine");
    let target = quarantine.join(format!("{sha512}-{}", uuid::Uuid::new_v4()));
    io::commit(|fs| {
        if fs.symlink_metadata_if_exists(path)?.is_some() {
            fs.create_dir_all(&quarantine)?;
            fs.rename_noreplace(path, &target)?;
        }

        Ok(())
    })
    .await
}

pub(crate) async fn remove_abandoned_staging(
    staging: &Path,
) -> crate::Result<()> {
    let staging = staging.to_owned();

    io::write_batch(move |fs| {
        for entry in fs.read_dir(&staging)? {
            let entry = entry?;

            if entry.file_name().to_string_lossy().starts_with(".tmp")
                && entry.file_type().is_ok_and(|kind| kind.is_file())
                && let Err(error) = fs.remove_file(&entry.path())
            {
                tracing::warn!(path = %entry.path().display(), "Could not remove abandoned staging file: {error}");
            }
        }

        Ok(())
    })
    .await
}

pub(super) async fn mark_readonly(
    path: &Path,
    metadata: Metadata,
) -> crate::Result<i64> {
    if metadata.permissions().readonly() {
        return Ok(crate::state::file_modified_at_ns(&metadata)? as i64);
    }
    io::commit(|_| mark_readonly_sync(path, metadata)).await
}

fn mark_readonly_sync(path: &Path, metadata: Metadata) -> crate::Result<i64> {
    let mut permissions = metadata.permissions();
    if !permissions.readonly() {
        permissions.set_readonly(true);
        set_permissions(path, permissions)?;
    }
    Ok(crate::state::file_modified_at_ns(&metadata)? as i64)
}

pub(in crate::state::content_store) async fn publish_staged_file(
    root: &Path,
    destination: &Path,
    temporary: TempPath,
    hash: &str,
) -> crate::Result<i64> {
    let parent = destination_parent(destination)?;
    let hash = hash.to_owned();
    let directory = root.to_owned();
    let path = destination.to_owned();
    let existing = io::read_batch(move |fs| -> crate::Result<_> {
        check_parents(fs, &directory, &path)?;
        let Some(metadata) = fs.symlink_metadata_if_exists(&path)? else {
            return Ok(None);
        };
        if !metadata.is_file()
            || io::copy_sha512(fs.open(&path)?, sink(), |_| {})?.sha512 != hash
        {
            bail!(ErrorKind::ContentStoreError(format!(
                "content object {hash} needs repair before it can be replaced"
            )));
        }
        Ok(Some(metadata))
    })
    .await?;
    if let Some(metadata) = existing {
        return mark_readonly(destination, metadata).await;
    }

    let modified = io::commit(|fs| -> crate::Result<_> {
        check_parents(fs, root, destination)?;
        fs.create_dir_all(parent)?;
        check_parents(fs, root, destination)?;
        fs.persist(temporary, destination, true)?;
        mark_readonly_sync(destination, fs.metadata(destination)?)
    })
    .await?;
    io::sync_directory(parent).await?;
    Ok(modified)
}

pub(in crate::state::content_store) async fn quarantined_files(
    root: &Path,
    sha512: &str,
) -> crate::Result<Vec<PathBuf>> {
    let directory = root.join("quarantine");
    let prefix = format!("{sha512}-");

    io::read_batch(move |fs| {
        let entries = match fs.read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == IoErrorKind::NotFound => {
                return Ok(Vec::new());
            }
            Err(error) => return Err(error.into()),
        };

        let mut quarantined = Vec::new();

        for entry in entries {
            let entry = entry?;

            if entry.file_name().to_string_lossy().starts_with(&prefix)
                && entry.file_type()?.is_file()
            {
                quarantined.push(entry.path());
            }
        }

        Ok(quarantined)
    })
    .await
}

pub(in crate::state::content_store) async fn matches_any_file(
    path: &Path,
    originals: &[PathBuf],
) -> crate::Result<bool> {
    let candidate = path.to_path_buf();
    let originals = originals.to_vec();

    io::read_batch(move |_| {
        for original in originals {
            if same_file::is_same_file(&candidate, original)? {
                return Ok(true);
            }
        }

        Ok(false)
    })
    .await
}

pub(in crate::state::content_store) async fn is_regular_file(
    path: &Path,
    follow_links: bool,
) -> crate::Result<bool> {
    let metadata = if follow_links {
        io::metadata(path).await?
    } else {
        io::symlink_metadata(path).await?
    };

    Ok(metadata.is_file())
}

pub(in crate::state::content_store) async fn remove_unused_file(
    path: &Path,
) -> crate::Result<()> {
    if let Some(metadata) = io::symlink_metadata_if_exists(path).await? {
        if !metadata.is_file() {
            bail!(ErrorKind::ContentStoreError(
                "an unreferenced store object was replaced by an unexpected filesystem entry"
                    .into(),
            ));
        }

        remove_instance_file(path).await?;

        if let Some(parent) = path.parent() {
            let _ = io::remove_dir(parent).await;
        }
    }

    Ok(())
}

pub(in crate::state::content_store) async fn canonical_path(
    path: &Path,
) -> crate::Result<Option<PathBuf>> {
    match fs::canonicalize(path).await {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == IoErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}
