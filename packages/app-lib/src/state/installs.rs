use tokio::sync::Semaphore;

const MAX_CONCURRENT_INSTALL_JOBS: usize = 3;

/// Limits install job concurrency.
pub(crate) struct Installs {
    pub(crate) job_semaphore: Semaphore,
    pub(crate) db_semaphore: Semaphore,
}

impl Installs {
    pub(crate) fn new() -> Self {
        Self {
            job_semaphore: Semaphore::new(MAX_CONCURRENT_INSTALL_JOBS),
            db_semaphore: Semaphore::new(1),
        }
    }
}
