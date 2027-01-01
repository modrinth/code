use super::{IOError, OpenMode, open_no_follow};
use std::fs::{self, File, Metadata};
use std::io::{self, BufReader, Error, Read, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use tempfile::{Builder, NamedTempFile, TempDir, TempPath};
use tokio::sync::OwnedSemaphorePermit;
use zip::ZipArchive;

/// Synchronous reads on a blocking thread.
pub struct ReadIo;

/// Synchronous reads and writes in a write batch.
pub struct WriteIo {
    pub(super) _permit: Option<OwnedSemaphorePermit>,
}

impl Deref for WriteIo {
    type Target = ReadIo;

    fn deref(&self) -> &ReadIo {
        &ReadIo
    }
}

fn at_path<'a, T>(
    path: &'a Path,
    operation: impl FnOnce(&'a Path) -> io::Result<T>,
) -> Result<T, IOError> {
    operation(path).map_err(|error| IOError::with_path(error, path))
}

impl ReadIo {
    pub fn read(&self, path: &Path) -> Result<Vec<u8>, IOError> {
        at_path(path, fs::read)
    }

    pub fn exists(&self, path: &Path) -> Result<bool, IOError> {
        at_path(path, fs::exists)
    }

    pub fn metadata(&self, path: &Path) -> Result<Metadata, IOError> {
        at_path(path, fs::metadata)
    }

    pub fn symlink_metadata(&self, path: &Path) -> Result<Metadata, IOError> {
        at_path(path, fs::symlink_metadata)
    }

    pub fn open(&self, path: &Path) -> Result<File, IOError> {
        at_path(path, File::open)
    }

    pub fn open_zip(
        &self,
        path: &Path,
    ) -> crate::Result<ZipArchive<BufReader<File>>> {
        Ok(ZipArchive::new(BufReader::new(self.open(path)?))?)
    }

    pub fn read_to_string(&self, path: &Path) -> Result<String, IOError> {
        at_path(path, fs::read_to_string)
    }

    pub fn symlink_metadata_if_exists(
        &self,
        path: &Path,
    ) -> Result<Option<Metadata>, IOError> {
        super::optional(self.symlink_metadata(path))
    }

    pub fn read_dir(&self, path: &Path) -> Result<fs::ReadDir, IOError> {
        at_path(path, fs::read_dir)
    }

    pub fn read_no_follow(
        &self,
        folder: &Path,
        path: &Path,
    ) -> Result<Vec<u8>, IOError> {
        let mut contents = Vec::new();

        open_no_follow(folder, path, OpenMode::Read)
            .and_then(|mut file| file.read_to_end(&mut contents))
            .map_err(|e| IOError::with_path(e, folder.join(path)))?;

        Ok(contents)
    }
}

impl WriteIo {
    pub fn create_dir(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::create_dir)
    }

    pub fn create_dir_all(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::create_dir_all)
    }

    pub fn remove_file(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::remove_file)
    }

    pub fn remove_dir(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::remove_dir)
    }

    pub(crate) fn discard_dir(&self, path: &Path) -> Result<PathBuf, IOError> {
        let discarded =
            path.with_file_name(format!(".discard-{}", uuid::Uuid::new_v4()));
        self.rename_noreplace(path, &discarded)?;
        Ok(discarded)
    }

    pub fn remove_dir_all(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::remove_dir_all)
    }

    pub fn create(&self, path: &Path) -> Result<File, IOError> {
        at_path(path, File::create)
    }

    pub fn rename(&self, from: &Path, to: &Path) -> Result<(), IOError> {
        fs::rename(from, to).map_err(|e| IOError::between(e, from, to))
    }

    /// Atomically move a file or directory only if the destination is vacant.
    pub(crate) fn rename_noreplace(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<(), IOError> {
        let between = |error| IOError::between(error, from, to);

        cfg_select! {
            any(
                target_vendor = "apple",
                target_os = "linux",
                target_os = "android"
            ) => {
                use rustix::fs::{CWD, RenameFlags, renameat_with};

                let flags = RenameFlags::NOREPLACE;
                let result = renameat_with(CWD, from, CWD, to, flags)
                    .map_err(Error::from);
            }

            windows => {
                use std::path::{Component, Prefix, absolute};
                use windows::Win32::Foundation::{MAX_PATH, WIN32_ERROR};
                use windows::Win32::Storage::FileSystem::MoveFileExW;
                use windows_core::HSTRING;

                let paths = [
                    absolute(from).map_err(between)?,
                    absolute(to).map_err(between)?,
                ];
                let [from, to] = paths.map(|path| {
                    let wide = HSTRING::from(path.as_path());
                    if wide.len() < MAX_PATH as usize {
                        return wide;
                    }

                    let first = path.components().next();
                    let Some(Component::Prefix(drive)) = first else {
                        return wide;
                    };
                    let (prefix, rest) = match drive.kind() {
                        Prefix::Disk(_) => (r"\\?\", &wide[..]),
                        Prefix::UNC(..) => (r"\\?\UNC\", &wide[2..]),
                        _ => return wide,
                    };
                    let mut long: Vec<_> = prefix.encode_utf16().collect();
                    long.extend_from_slice(rest);
                    HSTRING::from_wide(&long)
                });

                // SAFETY: Both strings stay valid and NUL-terminated.
                let result = unsafe {
                    MoveFileExW(&from, &to, Default::default())
                }
                .map_err(|error| match WIN32_ERROR::from_error(&error) {
                    Some(code) => Error::from_raw_os_error(code.0 as i32),
                    None => Error::other(error),
                });
            }

            _ => {
                let result = Err(io::ErrorKind::Unsupported.into());
            }
        }

        result.map_err(between)
    }

    pub fn copy(&self, from: &Path, to: &Path) -> Result<u64, IOError> {
        fs::copy(from, to).map_err(|e| IOError::between(e, from, to))
    }

    pub fn copy_writable(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<File, IOError> {
        let mut input = self.open(from)?;

        let mut permissions = input
            .metadata()
            .map_err(|e| IOError::with_path(e, from))?
            .permissions();

        let mut output = self.create(to)?;

        io::copy(&mut input, &mut output)
            .map_err(|e| IOError::between(e, from, to))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            permissions.set_mode(permissions.mode() | 0o200);
        }

        #[cfg(not(unix))]
        permissions.set_readonly(false);

        fs::set_permissions(to, permissions)
            .map_err(|e| IOError::with_path(e, to))?;

        Ok(output)
    }

    pub fn sync_directory(&self, path: &Path) -> Result<(), IOError> {
        #[cfg(unix)]
        self.open(path)?
            .sync_all()
            .map_err(|e| IOError::with_path(e, path))?;

        #[cfg(not(unix))]
        let _ = path;

        Ok(())
    }

    pub fn temporary_copy(
        &self,
        source: &Path,
        directory: &Path,
    ) -> Result<TempPath, IOError> {
        let temporary = Builder::new()
            .prefix(".modrinth-")
            .suffix(".tmp")
            .tempfile_in(directory)
            .map_err(|e| IOError::with_path(e, directory))?
            .into_temp_path();

        self.copy_writable(source, &temporary)?
            .sync_all()
            .map_err(|e| IOError::with_path(e, &temporary))?;

        Ok(temporary)
    }

    pub fn persist(
        &self,
        temporary: TempPath,
        path: &Path,
        create_only: bool,
    ) -> Result<(), IOError> {
        if create_only {
            temporary.persist_noclobber(path)
        } else {
            temporary.persist(path)
        }
        .map_err(|error| IOError::with_path(error.error, path))
    }

    pub fn temporary_dir(&self) -> Result<TempDir, IOError> {
        tempfile::tempdir().map_err(IOError::from)
    }

    pub(crate) fn temporary_dir_in(
        &self,
        parent: &Path,
    ) -> Result<TempDir, IOError> {
        at_path(parent, tempfile::tempdir_in)
    }

    pub fn temporary_file_in(
        &self,
        directory: &Path,
    ) -> Result<NamedTempFile, IOError> {
        at_path(directory, NamedTempFile::new_in)
    }

    pub fn temporary_for(&self, path: &Path) -> Result<NamedTempFile, IOError> {
        let parent = path
            .parent()
            .ok_or_else(|| Error::other("missing parent directory"))?;

        self.temporary_file_in(parent)
    }

    pub(crate) fn temporary_for_with_parents(
        &self,
        path: &Path,
    ) -> Result<NamedTempFile, IOError> {
        if let Some(parent) = path.parent() {
            self.create_dir_all(parent)?;
        }
        self.temporary_for(path)
    }

    pub fn write_atomic(
        &self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), IOError> {
        if let Some(parent) = path.parent() {
            self.create_dir_all(parent)?;
        }

        self.write(path, bytes)
    }

    pub fn write(&self, path: &Path, bytes: &[u8]) -> Result<(), IOError> {
        self.persist(self.stage_bytes(path, bytes)?, path, false)
    }

    pub(crate) fn stage_bytes(
        &self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<TempPath, IOError> {
        let mut file = self.temporary_for(path)?;

        file.write_all(bytes)
            .map_err(|e| IOError::with_path(e, path))?;

        Ok(file.into_temp_path())
    }
}
