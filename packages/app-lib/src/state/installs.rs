use std::sync::Arc;
use tokio::sync::Semaphore;

const MAX_CONCURRENT_INSTALL_JOBS: usize = 3;

/// Limits install job concurrency.
pub(crate) struct Installs {
    /// Allow queued instances to be prepared while all install slots are busy.
    pub(crate) preparation_semaphore: Semaphore,
    pub(crate) job_semaphore: Arc<Semaphore>,
    pub(crate) db_semaphore: Semaphore,
}

impl Installs {
    pub(crate) fn new() -> Self {
        Self {
            preparation_semaphore: Semaphore::new(MAX_CONCURRENT_INSTALL_JOBS),
            job_semaphore: Arc::new(Semaphore::new(
                MAX_CONCURRENT_INSTALL_JOBS,
            )),
            db_semaphore: Semaphore::new(1),
        }
    }
}
