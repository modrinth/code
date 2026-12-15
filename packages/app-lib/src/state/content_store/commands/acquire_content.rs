use crate::ErrorKind;
use crate::state::content_store::adapters::downloads;
use crate::state::content_store::adapters::filesystem;
use crate::state::content_store::adapters::sqlite as catalog;
use crate::state::content_store::{
    ContentStore, GetFileResult, StoredFileHandle, StoredFileMetadata,
    StoredFileStatus, validate_digest,
};
use crate::util::content_hash::temporary_file;
use crate::util::fetch::{DownloadMeta, FetchProgressFn, FetchSemaphore};
use crate::util::io;
use anyhow::{Context, bail};
use bytes::Bytes;
use std::path::Path;
use tempfile::NamedTempFile;
use tokio::fs::File;
use tokio::sync::OnceCell;

impl ContentStore {
    pub(crate) async fn get_or_download_file(
        &self,
        mirrors: &[&str],
        sha512: Option<&str>,
        size: Option<u64>,
        download_meta: Option<&DownloadMeta>,
        semaphore: &FetchSemaphore,
        progress: Option<&mut FetchProgressFn<'_>>,
    ) -> crate::Result<GetFileResult> {
        let sha512 = sha512.ok_or_else(|| {
            ErrorKind::ContentStoreError(
                "content download is missing a SHA-512 hash".into(),
            )
        })?;
        validate_digest(sha512, 128)?;
        let _acquisition = self.download_lock(sha512).lock().await;
        if let Some(stored_file) = self.lookup(Some(sha512), size).await? {
            return Ok(GetFileResult {
                stored_file,
                reused: true,
            });
        }
        let download = downloads::download(
            &self.staging,
            &self.pool,
            mirrors,
            download_meta,
            semaphore,
            progress,
        )
        .await?;
        if sha512 != download.sha512 {
            bail!(ErrorKind::ContentStoreError(format!(
                "downloaded content SHA-512 mismatch: expected {sha512}, got {}",
                download.sha512,
            )));
        }
        if let Some(expected_size) = size
            && expected_size != download.size
        {
            tracing::warn!(
                expected_size,
                actual_size = download.size,
                sha512 = %download.sha512,
                "Downloaded content matches SHA-512 but differs from the declared size; using its actual size"
            );
        }
        let sources = mirrors
            .iter()
            .filter_map(|source| {
                let url = url::Url::parse(source).ok()?;
                (url.scheme() == "https"
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none())
                .then(|| source.to_string())
            })
            .collect::<Vec<_>>();
        let stored_file = self
            .save_staged_file(download.into_staged()?, &sources)
            .await?;
        Ok(GetFileResult {
            stored_file,
            reused: false,
        })
    }

    pub(crate) async fn store_file(
        &self,
        source: &Path,
    ) -> crate::Result<StoredFileHandle> {
        if let Some(stored_file) = self.find_file_by_path(source).await? {
            return Ok(stored_file);
        }

        let hashes = io::hash_file(source).await?;

        if let Some(stored_file) =
            self.lookup(Some(&hashes.sha512), Some(hashes.size)).await?
        {
            return Ok(stored_file);
        }

        let staged = self.stage_file(source).await?;

        self.save_staged_file(staged, &[]).await
    }

    pub(crate) async fn stage_zip_entry(
        &self,
        archive: &mut io::ZipReader,
        index: usize,
        progress: Option<&mut io::ExtractProgressFn<'_>>,
    ) -> crate::Result<io::StagedFile<NamedTempFile>> {
        let staging = self.staging.clone();
        let size = archive.entries()[index].size;

        archive
            .write_entry(index, progress, move |fs, entry, sender| {
                filesystem::require_staging_space(&staging, size)?;

                let file = fs.temporary_file_in(&staging)?;

                io::StagedFile::copy_from(entry, file, Some(sender))
            })
            .await
    }

    pub(crate) async fn store_zip_entry(
        &self,
        staged: io::StagedFile<NamedTempFile>,
    ) -> crate::Result<StoredFileHandle> {
        if let Some(mut existing) =
            self.lookup(Some(&staged.sha512), Some(staged.size)).await?
        {
            existing.sha1 = OnceCell::new_with(Some(staged.sha1));

            return Ok(existing);
        }

        let staged = io::write_batch(move |_| staged.sync()).await?;

        self.save_staged_file(staged, &[]).await
    }

    pub(in crate::state::content_store) async fn save_staged_file(
        &self,
        staged: io::StagedFile,
        sources: &[String],
    ) -> crate::Result<StoredFileHandle> {
        if staged.file.parent() != Some(self.staging.as_path()) {
            bail!(ErrorKind::ContentStoreError(
                "content was not staged in the shared store".into()
            ));
        }

        let io::StagedFile {
            file: temporary,
            size,
            sha1,
            sha512: hash,
        } = staged;

        let guard = self.lease().await;
        let _publication = self.publish_lock(&hash).lock().await;

        if let Some(mut existing) = self
            .lookup_with_guard(Some(&hash), Some(size), guard.clone())
            .await?
        {
            existing.sha1 = OnceCell::new_with(Some(sha1));

            return Ok(existing);
        }

        let destination = self
            .root
            .join(crate::state::content_store::object_relative_path(&hash)?);

        let modified_as = filesystem::publish_staged_file(
            &self.root,
            &destination,
            temporary,
            &hash,
        )
        .await?;

        let stored_file = StoredFileMetadata {
            sha512: hash,
            size: size.try_into().context(ErrorKind::ContentStoreError(
                "content file is too large".into(),
            ))?,
            status: StoredFileStatus::Ready,
            modified_as,
            last_used_at: chrono::Utc::now().timestamp(),
            sources: catalog::encode_sources(sources)?,
        };

        catalog::save_file(&self.pool, &stored_file).await?;

        Ok(StoredFileHandle {
            sha1: OnceCell::new_with(Some(sha1)),
            metadata: stored_file,
            path: destination,
            _guard: guard,
        })
    }

    pub(crate) async fn store_bytes(
        &self,
        bytes: Bytes,
    ) -> crate::Result<StoredFileHandle> {
        let staged = self.stage_bytes(bytes, false).await?;

        self.save_staged_file(staged, &[]).await
    }

    pub(in crate::state::content_store) async fn stage_bytes(
        &self,
        bytes: Bytes,
        check_space: bool,
    ) -> crate::Result<io::StagedFile> {
        let staging = self.staging.clone();

        io::write_batch(move |fs| {
            if check_space {
                filesystem::require_staging_space(
                    &staging,
                    bytes.len() as u64,
                )?;
            }

            io::StagedFile::copy_from(
                &bytes[..],
                fs.temporary_file_in(&staging)?,
                None,
            )?
            .sync()
        })
        .await
    }

    pub(crate) async fn temporary(
        &self,
    ) -> crate::Result<(File, tempfile::TempPath)> {
        temporary_file(Some(&self.staging)).await
    }

    pub(crate) fn require_staging_space(&self, size: u64) -> crate::Result<()> {
        filesystem::require_staging_space(&self.staging, size)
    }

    pub(in crate::state::content_store) async fn stage_file(
        &self,
        source: &Path,
    ) -> crate::Result<io::StagedFile> {
        let staging = self.staging.clone();
        let source = source.to_owned();

        io::write_batch(move |fs| filesystem::stage_file(fs, &staging, &source))
            .await
    }
}
