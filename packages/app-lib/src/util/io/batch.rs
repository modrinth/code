use super::{IOError, OpenMode, open_no_follow};
use std::fs::{self, File, Metadata};
use std::io::{self, BufReader, Error, Read, Write};
use std::ops::Deref;
use std::path::Path;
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
        match self.symlink_metadata(path) {
            Ok(metadata) => Ok(Some(metadata)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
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

    pub fn remove_dir_all(&self, path: &Path) -> Result<(), IOError> {
        at_path(path, fs::remove_dir_all)
    }

    pub fn create(&self, path: &Path) -> Result<File, IOError> {
        at_path(path, File::create)
    }

    pub fn rename(&self, from: &Path, to: &Path) -> Result<(), IOError> {
        fs::rename(from, to).map_err(|e| IOError::between(e, from, to))
    }

    pub(super) fn move_recursive(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<(), IOError> {
        if self.metadata(from)?.is_file() {
            self.copy(from, to)?;

            return self.remove_file(from);
        }

        self.create_dir(to)?;

        for entry in self.read_dir(from)? {
            let entry = entry.map_err(|e| IOError::with_path(e, from))?;

            self.move_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }

        Ok(())
    }

    pub fn copy(&self, from: &Path, to: &Path) -> Result<u64, IOError> {
        fs::copy(from, to).map_err(|e| IOError::between(e, from, to))
    }

    pub fn copy_with_parents(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<(), IOError> {
        if let Some(parent) = to.parent() {
            self.create_dir_all(parent)?;
        }

        self.copy(from, to)?;

        Ok(())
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
        self.create_dir_all(directory)?;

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
        let mut file = self.temporary_for(path)?;

        file.write_all(bytes)
            .map_err(|e| IOError::with_path(e, path))?;

        self.persist(file.into_temp_path(), path, false)
    }
}
