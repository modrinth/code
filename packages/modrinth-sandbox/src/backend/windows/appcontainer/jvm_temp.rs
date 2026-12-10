use std::{
    fs::{File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;
use windows::Win32::{
    Security::{Authorization::SE_FILE_OBJECT, PSID},
    Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
    },
};

use super::{AclChange, update_acl};

#[derive(Debug)]
pub(super) struct JvmTempDir {
    directory: TempDir,
    _storage: [File; 2],
}

impl JvmTempDir {
    pub(super) fn create(
        container: &Path,
        temp_state: &Path,
        working_directory: Option<&Path>,
        sid: &PSID,
    ) -> Result<Self> {
        let storage = [pin_directory(container)?, pin_directory(temp_state)?];
        let mut instance = DefaultHasher::new();
        working_directory.hash(&mut instance);
        let directory = tempfile::Builder::new()
            .prefix(&format!("{:016x}-temp-", instance.finish()))
            .rand_bytes(12)
            .tempdir_in(temp_state)?;
        let _pinned = pin_directory(directory.path())?;
        update_acl(
            sid,
            directory.path(),
            SE_FILE_OBJECT,
            AclChange::GrantNewDirectory,
        )?;
        Ok(Self {
            directory,
            _storage: storage,
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.directory.path()
    }
}

/// Keep the package from redirecting the launcher's creation or cleanup to a
/// different tree. Opening the directory itself does not lock its children
fn pin_directory(path: &Path) -> Result<File> {
    let directory = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(
            (FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0,
        )
        .open(path)
        .with_context(|| {
            format!("opening package storage {}", path.display())
        })?;
    let metadata = directory.metadata()?;
    ensure!(
        metadata.is_dir()
            && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0,
        "expected a package storage directory, not a file or reparse point: {}",
        path.display()
    );
    Ok(directory)
}
