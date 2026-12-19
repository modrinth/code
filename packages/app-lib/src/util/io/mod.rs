//! Async filesystem helpers and synchronous batch operations.
mod archive;
mod batch;
mod executor;
mod hash;
mod stream;

pub(crate) use archive::{ExtractProgressFn, ZipReader, read_zip_json};
pub use batch::{ReadIo, WriteIo};
pub(crate) use executor::{commit, persist};
pub use executor::{
    read_batch, read_batch_labelled, write_batch, write_batch_labelled,
};
#[cfg(test)]
pub(crate) use hash::sha512_bytes;
pub(crate) use hash::{
    FileHashes, StagedFile, StagedHasher, copy_and_hash, copy_sha512,
    encode_hex, hash_file, hash_file_with_progress, read_chunks, sha1,
    sha1_async, sha1_bytes, sha1_file, sha1_file_with_progress, sha1_reader,
};
pub(crate) use stream::BUFFER_SIZE;
pub use stream::TempWriter;

use anyhow::{Context, Result};
use bytes::Bytes;
use serde::de::DeserializeOwned;
use std::env::temp_dir;
use std::fs::{self, File, Metadata};
use std::io::{Error as StdIoError, ErrorKind, Result as IoResult};
use std::path::{Component, Path, PathBuf};
use tempfile::{NamedTempFile, TempDir, TempPath};
use tokio::fs as async_fs;
use tracing::instrument;

#[cfg(unix)]
use rustix::fs::{Mode, OFlags};
#[cfg(unix)]
use rustix::io::Errno;
#[cfg(unix)]
use std::os::fd::OwnedFd;

#[derive(Debug, thiserror::Error)]
pub enum IOError {
    #[error("{source}, path: {path}")]
    IOPathError {
        #[source]
        source: StdIoError,
        path: String,
    },
    #[error("{source}, from: {}, to: {}", from.display(), to.display())]
    IOTransferError {
        #[source]
        source: StdIoError,
        from: PathBuf,
        to: PathBuf,
    },
    #[error(transparent)]
    IOError(#[from] StdIoError),
}

impl IOError {
    pub fn with_path(source: StdIoError, path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();

        Self::IOPathError {
            source,
            path: path.to_string_lossy().to_string(),
        }
    }

    fn between(source: StdIoError, from: &Path, to: &Path) -> Self {
        Self::IOTransferError {
            source,
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::IOPathError { source, .. }
            | Self::IOTransferError { source, .. }
            | Self::IOError(source) => source.kind(),
        }
    }
}

/// Treat only a missing entry as absent. Permission and confinement errors
/// must still reach the caller.
pub(crate) fn optional<T>(
    result: Result<T, IOError>,
) -> Result<Option<T>, IOError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf, IOError> {
    let path = path.as_ref();

    dunce::canonicalize(path).map_err(|e| IOError::with_path(e, path))
}

#[instrument(level = "trace", skip_all)]
pub async fn read_dir(
    path: impl AsRef<Path>,
) -> Result<async_fs::ReadDir, IOError> {
    let path = path.as_ref();

    async_fs::read_dir(path)
        .await
        .map_err(|e| IOError::with_path(e, path))
}

macro_rules! async_path_operation {
    (read, $name:ident, $output:ty) => {
        #[instrument(level = "trace", skip_all)]
        pub async fn $name(path: impl AsRef<Path>) -> Result<$output, IOError> {
            let path = path.as_ref().to_owned();
            read_batch(move |fs| fs.$name(&path)).await
        }
    };
    (commit, $name:ident) => {
        #[instrument(level = "trace", skip_all)]
        pub async fn $name(path: impl AsRef<Path>) -> Result<(), IOError> {
            let path = path.as_ref();
            commit(|fs| fs.$name(path)).await
        }
    };
}

async_path_operation!(read, read, Vec<u8>);
async_path_operation!(read, exists, bool);
async_path_operation!(read, metadata, Metadata);
async_path_operation!(read, symlink_metadata, Metadata);
async_path_operation!(commit, create_dir);
async_path_operation!(commit, create_dir_all);
async_path_operation!(commit, remove_file);
async_path_operation!(commit, remove_dir);

pub async fn remove_dir_all(path: impl AsRef<Path>) -> Result<(), IOError> {
    let path = path.as_ref();
    let discarded = commit(|fs| {
        let metadata = fs.symlink_metadata(path)?;
        if !metadata.is_dir() && !metadata.is_symlink() {
            return Err(IOError::with_path(
                ErrorKind::NotADirectory.into(),
                path,
            ));
        }
        fs.discard_dir(path)
    })
    .await?;
    remove_discarded(discarded).await
}

/// Swaps a staged directory into place and restores the previous one on failure.
/// The caller serializes installs to the same destination.
pub(crate) async fn publish_directory(
    staging: TempDir,
    root: &Path,
    name: &str,
) -> crate::Result<()> {
    let package = staging.path().join(name);
    let install_dir = root.join(name);
    let staging = commit(|fs| -> crate::Result<_> {
        let previous = staging.path().join(uuid::Uuid::new_v4().to_string());
        let replacing =
            optional(fs.rename_noreplace(&install_dir, &previous))?.is_some();
        if let Err(error) = fs.rename_noreplace(&package, &install_dir) {
            if replacing
                && let Err(restore) =
                    fs.rename_noreplace(&previous, &install_dir)
            {
                let _ = staging.keep();
                tracing::error!(
                    path = %previous.display(),
                    %restore,
                    "Could not restore previous installation"
                );
            }
            return Err(error.into());
        }
        Ok(staging)
    })
    .await?;

    if let Err(error) = remove_discarded(staging.keep()).await {
        tracing::warn!(%error, "Could not clean up staging directory");
    }
    Ok(())
}

/// Only for private directories that cannot be reused by another operation.
pub(crate) async fn remove_discarded(path: PathBuf) -> Result<(), IOError> {
    tokio::spawn(write_batch(move |fs| fs.remove_dir_all(&path)))
        .await
        .map_err(StdIoError::other)?
}

/// Moves directories into staging so a cancelled recursive delete cannot
/// remove a replacement at the original path.
pub(crate) async fn remove_path(
    path: &Path,
    staging_dir: &Path,
) -> Result<(), IOError> {
    let discarded = staging_dir.join(uuid::Uuid::new_v4().to_string());
    let moved = commit(|fs| {
        let Some(metadata) = fs.symlink_metadata_if_exists(path)? else {
            return Ok::<_, IOError>(false);
        };
        if !metadata.is_dir() {
            fs.remove_file(path)?;
            return Ok(false);
        }
        fs.rename_noreplace(path, &discarded)?;
        Ok(true)
    })
    .await?;
    if moved {
        remove_discarded(discarded).await?;
    }
    Ok(())
}

/// Detects the text encoding and replaces invalid sequences with U+FFFD.
pub async fn read_any_encoding_to_string(
    path: impl AsRef<Path>,
) -> Result<(String, &'static encoding_rs::Encoding), IOError> {
    let file_bytes = read(path).await?;

    let file_encoding = {
        let mut encoding_detector = chardetng::EncodingDetector::new(
            chardetng::Iso2022JpDetection::Allow,
        );

        encoding_detector.feed(&file_bytes, true);

        encoding_detector.guess(None, chardetng::Utf8Detection::Allow)
    };

    let (file_string, actual_file_encoding, _) =
        file_encoding.decode(&file_bytes);

    Ok((file_string.to_string(), actual_file_encoding))
}

#[instrument(level = "trace", skip_all)]
pub async fn read_json<T: DeserializeOwned + Send + 'static>(
    path: &Path,
) -> crate::Result<T> {
    let path = path.to_owned();

    read_batch(move |fs| Ok(serde_json::from_slice(&fs.read(&path)?)?)).await
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OpenMode {
    Read,
    /// Clears the file before appending.
    Truncate,
}

/// Opens a file without following symlinks in `path`.
///
/// `folder` must be trusted and may be a symlink.
/// Writes create missing parent directories.
#[cfg(unix)]
pub(crate) fn open_no_follow(
    folder: &Path,
    path: &Path,
    mode: OpenMode,
) -> IoResult<File> {
    use rustix::fs::{mkdirat, openat};

    // Avoid blocking on pipes.
    const COMMON_FLAGS: OFlags = OFlags::NOFOLLOW
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);

    const FOLDER_FLAGS: OFlags =
        COMMON_FLAGS.union(OFlags::RDONLY).union(OFlags::DIRECTORY);

    let invalid_path =
        || StdIoError::new(ErrorKind::InvalidInput, "invalid path");

    let names = path
        .components()
        .map(|component| match component {
            Component::Normal(name) => Ok(name),
            _ => Err(invalid_path()),
        })
        .collect::<IoResult<Vec<_>>>()?;

    let (file_name, folder_names) =
        names.split_last().ok_or_else(invalid_path)?;

    let (flags, create_mode) = match mode {
        OpenMode::Read => (OFlags::RDONLY, Mode::empty()),
        OpenMode::Truncate => (
            OFlags::WRONLY | OFlags::APPEND | OFlags::CREATE,
            Mode::from_raw_mode(0o666),
        ),
    };

    let flags = COMMON_FLAGS | flags;

    let mut folder: OwnedFd = File::open(folder)?.into();

    let file = if let Some(file) =
        try_openat2(&folder, path, flags, create_mode)?
    {
        file
    } else {
        for name in folder_names {
            let mut child = openat(&folder, *name, FOLDER_FLAGS, Mode::empty());

            if mode != OpenMode::Read && matches!(child, Err(Errno::NOENT)) {
                match mkdirat(&folder, *name, Mode::from_raw_mode(0o777)) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(err) => return Err(err.into()),
                }

                child = openat(&folder, *name, FOLDER_FLAGS, Mode::empty());
            }

            folder = child?;
        }

        openat(&folder, *file_name, flags, create_mode)?
    };

    let file = File::from(file);

    if !file.metadata()?.is_file() {
        return Err(StdIoError::other("not a regular file"));
    }

    if mode == OpenMode::Truncate {
        file.set_len(0)?;
    }

    Ok(file)
}

/// Returns `None` to fall back to opening each path component.
#[cfg(target_os = "linux")]
fn try_openat2(
    folder: &OwnedFd,
    path: &Path,
    flags: OFlags,
    create_mode: Mode,
) -> IoResult<Option<OwnedFd>> {
    use rustix::fs::{ResolveFlags, openat2};
    use std::sync::atomic::{AtomicBool, Ordering};

    static SUPPORTS_OPENAT2: AtomicBool = AtomicBool::new(true);

    if !SUPPORTS_OPENAT2.load(Ordering::Relaxed) {
        return Ok(None);
    }

    // Retry on EAGAIN.
    for _ in 0..3 {
        let result = openat2(
            folder,
            path,
            flags,
            create_mode,
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
        );

        match result {
            Ok(file) => return Ok(Some(file)),
            Err(Errno::AGAIN) => {}
            Err(Errno::NOENT) if flags.contains(OFlags::CREATE) => {
                return Ok(None);
            }
            Err(Errno::NOSYS | Errno::PERM) => {
                SUPPORTS_OPENAT2.store(false, Ordering::Relaxed);

                return Ok(None);
            }
            Err(err) => return Err(err.into()),
        }
    }

    Ok(None)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn try_openat2(
    _folder: &OwnedFd,
    _path: &Path,
    _flags: OFlags,
    _create_mode: Mode,
) -> IoResult<Option<OwnedFd>> {
    Ok(None)
}

/// Relies on the Windows sandbox to restrict symlink creation.
#[cfg(not(unix))]
pub(crate) fn open_no_follow(
    folder: &Path,
    path: &Path,
    mode: OpenMode,
) -> IoResult<File> {
    let path = folder.join(path);

    match mode {
        OpenMode::Read => File::open(path),
        OpenMode::Truncate => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }

            // Windows requires separate opens to truncate and append.
            File::create(&path)?;

            fs::OpenOptions::new().append(true).open(path)
        }
    }
}

/// Creates a temporary file. `None` uses the system temp directory.
pub(crate) fn temporary_file(
    directory: Option<&Path>,
) -> impl Future<Output = Result<NamedTempFile, IOError>> {
    let directory = directory.map(Path::to_owned);

    write_batch(move |fs| {
        fs.temporary_file_in(&directory.unwrap_or_else(temp_dir))
    })
}

pub(crate) async fn temporary_dir() -> Result<TempDir, IOError> {
    write_batch(|fs| fs.temporary_dir()).await
}

pub(crate) async fn symlink_metadata_if_exists(
    path: &Path,
) -> Result<Option<Metadata>, IOError> {
    let path = path.to_owned();

    read_batch(move |fs| fs.symlink_metadata_if_exists(&path)).await
}

pub(crate) async fn sync_directory(path: &Path) -> crate::Result<()> {
    #[cfg(unix)]
    {
        let path = path.to_owned();

        write_batch(move |fs| fs.sync_directory(&path)).await?;
    }

    #[cfg(not(unix))]
    let _ = path;

    Ok(())
}

/// Publishes an export only after its writer has finished successfully.
pub(crate) async fn write_export(
    path: PathBuf,
    write: impl FnOnce(&mut File) -> crate::Result<()> + Send + 'static,
) -> crate::Result<()> {
    let (temporary, destination) = write_batch(move |fs| -> crate::Result<_> {
        let mut file = fs.temporary_for(&path)?;
        write(file.as_file_mut())?;
        Ok((file.into_temp_path(), path))
    })
    .await?;
    Ok(persist(temporary, &destination, false).await?)
}

/// Atomically replaces a file in an existing directory.
#[instrument(level = "trace", skip_all)]
pub async fn write(
    path: impl AsRef<Path>,
    data: impl AsRef<[u8]>,
) -> Result<(), IOError> {
    write_bytes(path.as_ref(), Bytes::copy_from_slice(data.as_ref())).await
}

/// Writes atomically, creating missing parent directories.
#[instrument(level = "trace", skip_all)]
pub async fn write_atomic(
    path: &Path,
    data: impl Into<Bytes>,
) -> Result<(), IOError> {
    if let Some(parent) = path.parent() {
        create_dir_all(parent).await?;
    }
    write_bytes(path, data.into()).await
}

async fn write_bytes(path: &Path, data: Bytes) -> Result<(), IOError> {
    let destination = path.to_owned();
    let temporary =
        write_batch(move |fs| fs.stage_bytes(&destination, &data)).await?;
    persist(temporary, path, false).await
}

pub fn is_same_disk(old_dir: &Path, new_dir: &Path) -> Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;

        // A symlink and its target can be on different disks.
        let old_meta = fs::symlink_metadata(old_dir)
            .with_context(|| format!("getting meta of old dir {old_dir:?}"))?;

        let new_meta = fs::symlink_metadata(new_dir)
            .with_context(|| format!("getting meta of new dir {new_dir:?}"))?;

        Ok(old_meta.dev() == new_meta.dev())
    }

    #[cfg(windows)]
    {
        let old_dir = canonicalize(old_dir)
            .with_context(|| format!("canonicalizing {old_dir:?}"))?;

        let new_dir = canonicalize(new_dir)
            .with_context(|| format!("canonicalizing {new_dir:?}"))?;

        let old_component = old_dir.components().next();
        let new_component = new_dir.components().next();

        match (old_component, new_component) {
            (Some(Component::Prefix(old)), Some(Component::Prefix(new))) => {
                Ok(old.as_os_str() == new.as_os_str())
            }
            _ => Ok(false),
        }
    }
}

pub(crate) async fn move_file(from: &Path, to: &Path) -> Result<()> {
    match rename_noreplace(from, to).await {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == ErrorKind::CrossesDevices => {}
        Err(error) => return Err(error.into()),
    }

    let (temporary, _) = stage_copy(from, to).await?;
    commit(|fs| {
        fs.persist(temporary, to, true)?;
        fs.remove_file(from)
    })
    .await?;
    Ok(())
}

pub async fn copy(
    from: impl AsRef<Path>,
    to: impl AsRef<Path>,
) -> Result<u64, IOError> {
    let (temporary, size) = stage_copy(from.as_ref(), to.as_ref()).await?;
    persist(temporary, to.as_ref(), false).await?;
    Ok(size)
}

async fn stage_copy(
    from: &Path,
    to: &Path,
) -> Result<(TempPath, u64), IOError> {
    let (from, to) = (from.to_owned(), to.to_owned());
    write_batch(move |fs| {
        let file = fs.temporary_for(&to)?.into_temp_path();
        let size = fs.copy(&from, &file)?;
        Ok((file, size))
    })
    .await
}

/// Creates a writable copy of the link target and syncs it to disk.
#[cfg(windows)]
#[instrument(level = "trace", skip_all)]
pub(crate) async fn copy_writable_synced(
    from: &Path,
    to: &Path,
) -> Result<(), IOError> {
    let (from, to) = (from.to_owned(), to.to_owned());

    write_batch_labelled("copy_link_target", move |fs| {
        fs.copy_writable(&from, &to)?
            .sync_all()
            .map_err(|e| IOError::with_path(e, to))
    })
    .await
}

pub async fn copy_with_parents(from: &Path, to: &Path) -> crate::Result<()> {
    if let Some(parent) = to.parent() {
        create_dir_all(parent).await?;
    }
    copy(from, to).await?;
    Ok(())
}

/// Clears the Windows temporary attribute before setting permissions.
pub(crate) fn clear_temporary_attribute(path: TempPath) -> IoResult<TempPath> {
    #[cfg(windows)]
    let path =
        TempPath::try_from_path(path.keep().map_err(|error| error.error)?)?;

    Ok(path)
}

pub async fn rename(from: &Path, to: &Path) -> Result<(), IOError> {
    commit(|fs| fs.rename(from, to)).await
}

pub(crate) async fn rename_noreplace(
    from: &Path,
    to: &Path,
) -> Result<(), IOError> {
    commit(|fs| fs.rename_noreplace(from, to)).await
}

/// Extracts a resource. Keep the returned directory alive while using it.
pub(crate) async fn resource_file(
    name: &'static str,
    bytes: &'static [u8],
) -> crate::Result<(TempDir, PathBuf)> {
    write_batch(move |fs| {
        let directory = fs.temporary_dir()?;
        let path = directory.path().join(name);

        fs.write(&path, bytes)?;

        Ok((directory, canonicalize(path)?))
    })
    .await
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    let mut value = bytes as f64;
    let mut unit = UNITS[0];

    for next_unit in UNITS.iter().skip(1) {
        if value < 1024.0 {
            break;
        }

        value /= 1024.0;
        unit = next_unit;
    }

    if unit == "B" {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {unit}")
    }
}
