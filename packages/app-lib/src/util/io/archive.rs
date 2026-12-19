use super::hash::{copy_sha1, with_progress};
use super::{WriteIo, persist, read_batch, read_batch_labelled, write_batch};
use anyhow::{Context, Result};
use bytes::Bytes;
use either::Either;
use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use std::fs::File;
use std::future::ready;
use std::io::{BufReader, Cursor, Read, sink};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::watch;
use tracing::instrument;
use zip::ZipArchive;

pub(crate) type ExtractProgressFn<'a> =
    dyn FnMut(u64) -> BoxFuture<'a, Result<()>> + Send + 'a;
type HashProgressFn<'a> = dyn FnMut(u64) -> Result<()> + Send + 'a;

type ZipSource = Either<BufReader<File>, Cursor<Bytes>>;

#[derive(Clone)]
pub(crate) struct ZipEntry {
    pub name: String,
    pub size: u64,
}

/// A ZIP reader with a shared cursor.
pub(crate) struct ZipReader {
    archive: Arc<Mutex<ZipArchive<ZipSource>>>,
    entries: Vec<ZipEntry>,
}

impl ZipReader {
    pub async fn open(path: &Path) -> Result<Self> {
        let path = path.to_owned();

        read_batch_labelled("open_zip", move |fs| {
            Self::new(Either::Left(BufReader::new(fs.open(&path)?)))
        })
        .await
    }

    pub async fn from_bytes(bytes: Bytes) -> Result<Self> {
        read_batch_labelled("open_zip_bytes", move |_| {
            Self::new(Either::Right(Cursor::new(bytes)))
        })
        .await
    }

    fn new(source: ZipSource) -> Result<Self> {
        let archive = ZipArchive::new(source)?;

        let entries = (0..archive.len())
            .map(|index| -> Result<_> {
                let entry = archive.by_index_data(index)?;

                Ok(ZipEntry {
                    name: entry.name()?.into_owned(),
                    size: entry.size(),
                })
            })
            .collect::<Result<_>>()?;

        Ok(Self {
            archive: Arc::new(Mutex::new(archive)),
            entries,
        })
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    /// Streams an entry on a blocking worker.
    #[instrument(level = "trace", skip(self, consume))]
    pub async fn stream_entry<T: Send + 'static>(
        &mut self,
        index: usize,
        consume: impl FnOnce(&mut dyn Read) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let archive = self.archive.clone();

        read_batch(move |_| {
            let mut archive = archive.lock();
            let mut entry = archive.by_index(index)?;

            consume(&mut entry)
        })
        .await
    }

    pub async fn hash_entry(
        &mut self,
        index: usize,
        mut progress: Option<&mut HashProgressFn<'_>>,
    ) -> Result<(u64, String)> {
        with_progress(
            |sender| {
                self.stream_entry(index, move |entry| {
                    copy_sha1(entry, sink(), sender)
                })
            },
            |bytes| {
                ready(progress.as_mut().map_or(Ok(()), |report| report(bytes)))
            },
        )
        .await
    }

    /// Streams an entry and waits for progress callbacks to finish.
    #[instrument(level = "trace", skip(self, progress, write))]
    pub(crate) async fn write_entry<T: Send + 'static>(
        &mut self,
        index: usize,
        mut progress: Option<&mut ExtractProgressFn<'_>>,
        write: impl FnOnce(&WriteIo, &mut dyn Read, watch::Sender<u64>) -> Result<T>
        + Send
        + 'static,
    ) -> Result<T> {
        let archive = self.archive.clone();

        with_progress(
            |sender| {
                write_batch(move |fs| {
                    let mut archive = archive.lock();
                    let mut entry = archive.by_index(index)?;

                    write(fs, &mut entry, sender)
                })
            },
            |bytes| match progress.as_mut() {
                Some(report) => report(bytes),
                None => Box::pin(ready(Ok(()))),
            },
        )
        .await
    }

    /// Saves the file after the CRC check and final progress update.
    #[instrument(level = "trace", skip(self, path, progress))]
    pub async fn extract_entry(
        &mut self,
        index: usize,
        path: &Path,
        progress: Option<&mut ExtractProgressFn<'_>>,
    ) -> Result<(u64, String)> {
        let destination = path.to_owned();

        let (temporary, result) = self
            .write_entry(index, progress, move |fs, entry, sender| {
                if let Some(parent) = destination.parent() {
                    fs.create_dir_all(parent)?;
                }

                let mut file = fs.temporary_for(&destination)?;
                let result =
                    copy_sha1(entry, &mut file, sender).with_context(|| {
                        format!("extracting {}", destination.display())
                    })?;

                Ok((file.into_temp_path(), result))
            })
            .await?;

        persist(temporary, path, false).await?;

        Ok(result)
    }
}

/// Returns the first matching JSON entry and its uncompressed size.
pub(crate) async fn read_zip_json<T: DeserializeOwned + Send + 'static>(
    path: &Path,
    name: &str,
    max_size: u64,
) -> Result<(Option<T>, usize)> {
    let path = path.to_owned();
    let name = name.to_owned();

    read_batch(move |fs| {
        let mut archive = fs.open_zip(&path)?;

        let index = archive
            .file_names()
            .position(|entry| entry.is_ok_and(|value| value == name));

        let Some(index) = index else {
            return Ok((None, 0));
        };

        if archive.by_index_data(index)?.size() > max_size {
            return Ok((None, 0));
        }

        let mut bytes = Vec::new();

        archive
            .by_index(index)?
            .take(max_size.saturating_add(1))
            .read_to_end(&mut bytes)?;

        if bytes.len() as u64 > max_size {
            return Ok((None, 0));
        }

        Ok((Some(serde_json::from_slice(&bytes)?), bytes.len()))
    })
    .await
}

/// Extracts the archive with the zip crate's safety checks.
pub(crate) async fn extract_zip(path: &Path, destination: &Path) -> Result<()> {
    let path = path.to_owned();
    let destination = destination.to_owned();

    write_batch(move |fs| {
        fs.open_zip(&path)?.extract(destination)?;

        Ok(())
    })
    .await
}
