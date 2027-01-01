use super::{BUFFER_SIZE, read_batch};
use anyhow::{Context, Result};
use bytes::Bytes;
use sha1_smol::Sha1;
use sha2::{Digest, Sha512};
use std::future::ready;
use std::io::{self, Read, Write};
use std::path::Path;
use tempfile::{NamedTempFile, TempPath};
use tokio::fs::File;
use tokio::io::{
    AsyncRead, AsyncWrite, BufReader, copy_buf, sink as async_sink,
};
use tokio::sync::watch;
use tokio::task::spawn_blocking;
use tokio_util::io::InspectReader;
use tracing::instrument;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct FileHashes {
    pub sha512: String,
    pub size: u64,
}

/// A temporary file and its hashes. Sync and close it before publishing.
#[derive(Debug)]
pub(crate) struct StagedFile<T = TempPath> {
    pub file: T,
    pub size: u64,
    pub sha1: String,
    pub sha512: String,
}

#[derive(Default)]
pub(crate) struct StagedHasher {
    sha1: Sha1,
    sha512: Sha512,
}

impl StagedHasher {
    pub fn update(&mut self, bytes: &[u8]) {
        self.sha1.update(bytes);
        self.sha512.update(bytes);
    }

    pub fn finish<T>(self, file: T, size: u64) -> StagedFile<T> {
        StagedFile {
            file,
            size,
            sha1: self.sha1.hexdigest(),
            sha512: encode_hex(&self.sha512.finalize()),
        }
    }
}

impl StagedFile<NamedTempFile> {
    pub fn copy_from(
        reader: impl Read,
        mut file: NamedTempFile,
        progress: Option<watch::Sender<u64>>,
    ) -> Result<Self> {
        let mut hasher = StagedHasher::default();

        let size =
            read_chunks(reader, &mut vec![0; BUFFER_SIZE], |chunk, total| {
                file.write_all(chunk)?;
                hasher.update(chunk);

                if let Some(sender) = &progress {
                    report_progress(sender, total)?;
                }

                Ok(())
            })?;

        Ok(hasher.finish(file, size))
    }

    pub fn sync(self) -> Result<StagedFile> {
        self.file.as_file().sync_all()?;

        Ok(StagedFile {
            file: self.file.into_temp_path(),
            size: self.size,
            sha1: self.sha1,
            sha512: self.sha512,
        })
    }
}

pub(crate) async fn hash_file(path: &Path) -> Result<FileHashes> {
    hash_file_with_progress(path, &|_| {}).await
}

pub(crate) async fn hash_file_with_progress(
    path: &Path,
    on_read: &(dyn Fn(u64) + Send + Sync),
) -> Result<FileHashes> {
    let file = File::open(path).await?;

    copy_and_hash(file, &mut async_sink(), on_read).await
}

pub(crate) async fn copy_and_hash(
    input: impl AsyncRead + Unpin,
    output: &mut (impl AsyncWrite + Unpin),
    on_read: &(dyn Fn(u64) + Send + Sync),
) -> Result<FileHashes> {
    let mut hashes = Sha512::new();

    let size = {
        let reader = InspectReader::new(input, |bytes| {
            hashes.update(bytes);

            on_read(bytes.len() as u64);
        });

        let mut reader = BufReader::with_capacity(BUFFER_SIZE, reader);

        copy_buf(&mut reader, output).await?
    };

    Ok(FileHashes {
        sha512: encode_hex(&hashes.finalize()),
        size,
    })
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
pub(crate) fn sha512_bytes(bytes: &[u8]) -> String {
    encode_hex(&Sha512::digest(bytes))
}

pub(crate) fn sha1_bytes(bytes: &[u8]) -> String {
    Sha1::from(bytes).hexdigest()
}

pub(crate) async fn sha1_async(bytes: Bytes) -> Result<String> {
    Ok(spawn_blocking(move || sha1_bytes(&bytes)).await?)
}

pub(crate) async fn sha1_file(path: impl AsRef<Path>) -> Result<(u64, String)> {
    let path = path.as_ref().to_owned();

    read_batch(move |fs| {
        sha1(fs.open(&path)?)
            .with_context(|| format!("hashing {}", path.display()))
    })
    .await
}

#[instrument(level = "trace", skip_all)]
pub(crate) async fn sha1_file_with_progress(
    path: impl AsRef<Path>,
    mut progress: impl FnMut(u64) -> Result<()>,
) -> Result<(u64, String)> {
    let path = path.as_ref().to_owned();
    let mut current = 0;

    with_progress(
        |sender| {
            read_batch(move |fs| {
                let file = fs.open(&path)?;

                copy_sha1(file, io::sink(), sender)
                    .with_context(|| format!("hashing {}", path.display()))
            })
        },
        |bytes| {
            current += bytes;

            ready(progress(current))
        },
    )
    .await
}

/// Reports byte counts without blocking the worker.
/// Dropping the receiver stops the worker at the next chunk.
pub(crate) async fn with_progress<
    T,
    F: Future<Output = Result<T>>,
    P: Future<Output = Result<()>>,
>(
    start: impl FnOnce(watch::Sender<u64>) -> F,
    mut report: impl FnMut(u64) -> P,
) -> Result<T> {
    let (sender, mut receiver) = watch::channel(0);

    let updates = async move {
        let mut previous = 0;

        while receiver.changed().await.is_ok() {
            let current = *receiver.borrow_and_update();

            report(current - previous).await?;
            previous = current;
        }

        anyhow::Ok(())
    };

    // Wait for cleanup even if the callback fails.
    let (result, reported) = tokio::join!(start(sender), updates);

    reported?;

    result
}

pub(crate) fn sha1(reader: impl Read) -> io::Result<(u64, String)> {
    sha1_reader(reader, &mut vec![0; BUFFER_SIZE], |_, _| Ok(()))
}

pub(crate) fn copy_sha1(
    reader: impl Read,
    mut output: impl Write,
    progress: watch::Sender<u64>,
) -> Result<(u64, String)> {
    let result =
        sha1_reader(reader, &mut vec![0; BUFFER_SIZE], |chunk, total| {
            output.write_all(chunk)?;

            report_progress(&progress, total)
        })?;

    output.flush()?;

    Ok(result)
}

fn report_progress(sender: &watch::Sender<u64>, total: u64) -> io::Result<()> {
    sender
        .send(total)
        .map_err(|_| io::Error::other("hashing cancelled"))
}

/// Hashes a reader using the caller's buffer.
pub(crate) fn sha1_reader(
    reader: impl Read,
    buffer: &mut [u8],
    mut on_chunk: impl FnMut(&[u8], u64) -> io::Result<()>,
) -> io::Result<(u64, String)> {
    let mut hash = Sha1::new();

    let size = read_chunks(reader, buffer, |chunk, total| {
        hash.update(chunk);

        on_chunk(chunk, total)
    })?;

    Ok((size, hash.hexdigest()))
}

pub(crate) fn copy_sha512(
    reader: impl Read,
    mut output: impl Write,
    on_read: impl Fn(u64),
) -> io::Result<FileHashes> {
    let mut hash = Sha512::new();

    let size = read_chunks(reader, &mut vec![0; BUFFER_SIZE], |chunk, _| {
        output.write_all(chunk)?;
        hash.update(chunk);

        on_read(chunk.len() as u64);

        Ok(())
    })?;

    Ok(FileHashes {
        sha512: encode_hex(&hash.finalize()),
        size,
    })
}

pub(crate) fn read_chunks(
    mut reader: impl Read,
    buffer: &mut [u8],
    mut consume: impl FnMut(&[u8], u64) -> io::Result<()>,
) -> io::Result<u64> {
    let mut size = 0;

    loop {
        let n = match reader.read(buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                continue;
            }
            result => result?,
        };

        if n == 0 {
            return Ok(size);
        }

        size += n as u64;

        consume(&buffer[..n], size)?;
    }
}
