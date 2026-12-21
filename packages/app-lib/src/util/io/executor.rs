use super::{IOError, ReadIo, WriteIo};
use crate::State;
use std::any::type_name_of_val;
use std::io::Error;
use std::path::Path;
use std::time::Instant;
use tempfile::TempPath;
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::task::{block_in_place, spawn_blocking};
use tracing::{Span, instrument, trace};

/// Infers a trace label from the closure name.
fn operation_name(work: &impl Sized) -> &'static str {
    let name = type_name_of_val(work).trim_end_matches("::{{closure}}");

    name.rsplit("::").next().unwrap_or(name)
}

/// Runs reads on one blocking worker.
pub fn read_batch<T: Send + 'static, E: From<IOError> + Send + 'static>(
    work: impl FnOnce(&ReadIo) -> Result<T, E> + Send + 'static,
) -> impl Future<Output = Result<T, E>> {
    read_batch_labelled(operation_name(&work), work)
}

pub fn read_batch_labelled<
    T: Send + 'static,
    E: From<IOError> + Send + 'static,
>(
    operation: &'static str,
    work: impl FnOnce(&ReadIo) -> Result<T, E> + Send + 'static,
) -> impl Future<Output = Result<T, E>> {
    execute(operation, move || work(&ReadIo))
}

/// The worker holds the write permit until the batch finishes.
pub fn write_batch<T: Send + 'static, E: From<IOError> + Send + 'static>(
    work: impl FnOnce(&WriteIo) -> Result<T, E> + Send + 'static,
) -> impl Future<Output = Result<T, E>> {
    write_batch_labelled(operation_name(&work), work)
}

/// Runs a write batch with a custom trace label.
pub async fn write_batch_labelled<
    T: Send + 'static,
    E: From<IOError> + Send + 'static,
>(
    operation: &'static str,
    work: impl FnOnce(&WriteIo) -> Result<T, E> + Send + 'static,
) -> Result<T, E> {
    let fs = acquire_write().await?;

    execute(operation, move || work(&fs)).await
}

async fn acquire_write() -> Result<WriteIo, IOError> {
    let semaphore =
        State::get_if_initialized().map(|state| state.io_semaphore.clone());

    let permit = match semaphore {
        Some(semaphore) => {
            Some(semaphore.acquire_owned().await.map_err(Error::other)?)
        }
        None => None,
    };

    Ok(WriteIo { _permit: permit })
}

/// Runs the rename here so it can't execute after rollback.
pub(crate) async fn persist(
    temporary: TempPath,
    path: &Path,
    create_only: bool,
) -> Result<(), IOError> {
    commit(|fs| fs.persist(temporary, path, create_only)).await
}

/// Runs a short filesystem mutation to completion before its caller can be dropped.
pub(crate) async fn commit<T, E: From<IOError>>(
    work: impl FnOnce(&WriteIo) -> Result<T, E>,
) -> Result<T, E> {
    let fs = acquire_write().await?;
    let publish = || work(&fs);

    match Handle::current().runtime_flavor() {
        RuntimeFlavor::MultiThread => block_in_place(publish),
        _ => publish(),
    }
}

#[instrument(level = "trace", skip(work))]
async fn execute<T, E>(
    operation: &'static str,
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: From<IOError> + Send + 'static,
{
    let queued = Instant::now();
    let span = Span::current();

    spawn_blocking(move || {
        let _span = span.enter();
        let running = Instant::now();

        let result = work();

        trace!(
            operation,
            queue_wait_us = (running - queued).as_micros() as u64,
            execution_us = running.elapsed().as_micros() as u64,
            success = result.is_ok(),
            "Filesystem operation finished"
        );

        result
    })
    .await
    .map_err(|error| IOError::from(Error::other(error)))?
}
