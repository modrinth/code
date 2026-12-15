use super::{IOError, persist, temporary_file, write_batch_labelled};
use std::io::Write;
use std::path::Path;
use tempfile::{NamedTempFile, TempPath};
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) const BUFFER_SIZE: usize = 256 * 1024;

/// Buffers writes to a temporary file.
/// Dropping the writer discards unfinished writes.
pub struct TempWriter {
    file: NamedTempFile,
    buffer: Vec<u8>,
}

impl TempWriter {
    pub async fn new(directory: Option<&Path>) -> Result<Self, IOError> {
        Ok(Self {
            file: temporary_file(directory).await?,
            buffer: Vec::with_capacity(BUFFER_SIZE),
        })
    }

    pub async fn write(self, chunk: &[u8]) -> Result<Self, IOError> {
        let (writer, _) = self.copy_from(chunk).await?;

        Ok(writer)
    }

    /// Buffers incoming chunks without holding a write permit while reading.
    pub(crate) async fn copy_from(
        mut self,
        mut reader: impl AsyncRead + Unpin,
    ) -> Result<(Self, u64), IOError> {
        let mut size = 0;

        loop {
            let remaining = BUFFER_SIZE - self.buffer.len();

            let n = (&mut reader)
                .take(remaining as u64)
                .read_buf(&mut self.buffer)
                .await?;

            if n == 0 {
                return Ok((self, size));
            }

            size += n as u64;

            if self.buffer.len() == BUFFER_SIZE {
                self = write_batch_labelled("flush_staging_file", move |_| {
                    self.flush()
                })
                .await?;
            }
        }
    }

    fn flush(mut self) -> Result<Self, IOError> {
        self.file
            .write_all(&self.buffer)
            .map_err(|e| IOError::with_path(e, self.file.path()))?;

        self.buffer.clear();

        Ok(self)
    }

    /// Flushes the file and moves it to `path`.
    pub async fn finish_at(self, path: &Path) -> Result<(), IOError> {
        persist(self.finish().await?, path, false).await
    }

    /// Syncs and closes the file, then returns its temporary path.
    pub(crate) async fn finish(self) -> Result<TempPath, IOError> {
        write_batch_labelled("finish_staging_file", move |_| {
            let file = self.flush()?.file;

            file.as_file()
                .sync_all()
                .map_err(|e| IOError::with_path(e, file.path()))?;

            Ok(file.into_temp_path())
        })
        .await
    }
}
