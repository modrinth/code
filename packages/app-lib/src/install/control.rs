use super::events::emit_install_job;
use super::model::{InstallJobSnapshot, InstallJobStatus};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, LazyLock, OnceLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

static CONTROLS: LazyLock<Mutex<HashMap<Uuid, Arc<InstallControl>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

tokio::task_local! {
    pub(crate) static CURRENT_INSTALL: Arc<InstallControl>;
}

#[derive(Debug)]
enum Mode {
    Preparing,
    Queued,
    Running { _permit: OwnedSemaphorePermit },
    Paused,
    Canceling,
    Finishing,
}

impl Mode {
    fn can_run(&self) -> bool {
        matches!(self, Self::Preparing | Self::Running { .. })
    }
}

#[derive(Debug)]
pub(crate) struct InstallControl {
    pub(super) job_id: Uuid,
    instance_id: OnceLock<String>,
    pub(super) finished: CancellationToken,
    slots: Arc<Semaphore>,
    admission: tokio::sync::Mutex<()>,
    mode: watch::Sender<Mode>,
}

impl InstallControl {
    pub(crate) fn targets(&self, instance_id: &str) -> bool {
        self.instance_id.get().is_some_and(|id| id == instance_id)
    }

    pub(super) fn set_instance(
        &self,
        instance_id: String,
    ) -> crate::Result<()> {
        self.instance_id
            .set(instance_id)
            .map_err(|_| anyhow::anyhow!("install already has a target"))
    }

    pub(super) fn finish_preparation(&self) -> crate::Result<()> {
        let prepared = self.mode.send_if_modified(|mode| {
            if !matches!(mode, Mode::Preparing) {
                return false;
            }
            *mode = Mode::Queued;
            true
        });
        prepared.then_some(()).ok_or_else(canceled)
    }

    pub(super) fn set_paused(&self, paused: bool) -> crate::Result<()> {
        let mut result = Ok(());
        self.mode.send_if_modified(|mode| {
            *mode = match (&*mode, paused) {
                (Mode::Running { .. } | Mode::Queued, true) => Mode::Paused,
                (Mode::Paused, false) => Mode::Queued,
                (Mode::Preparing | Mode::Canceling | Mode::Finishing, _) => {
                    result = Err(unavailable());
                    return false;
                }
                _ => return false,
            };
            true
        });
        result
    }

    pub(super) fn cancel(&self) -> crate::Result<()> {
        let accepted = self.mode.send_if_modified(|mode| {
            if matches!(mode, Mode::Finishing) {
                return false;
            }
            *mode = Mode::Canceling;
            true
        });
        accepted.then_some(()).ok_or_else(unavailable)
    }

    pub(super) fn is_canceling(&self) -> bool {
        matches!(*self.mode.borrow(), Mode::Canceling)
    }

    /// One waiter per install joins the queue, even when many files resume at once.
    pub(crate) async fn checkpoint(&self) -> crate::Result<()> {
        if self.mode.borrow().can_run() {
            return Ok(());
        }
        let _admission = self.admission.lock().await;
        let mut mode = self.mode.subscribe();
        loop {
            let queued = match &*mode.borrow_and_update() {
                Mode::Preparing | Mode::Running { .. } => return Ok(()),
                Mode::Canceling => return Err(canceled()),
                Mode::Finishing => return Err(unavailable()),
                Mode::Paused => false,
                Mode::Queued => true,
            };
            let permit = tokio::select! {
                biased;
                _ = mode.changed() => continue,
                permit = self.slots.clone().acquire_owned(), if queued => permit?,
            };
            let admitted = self.mode.send_if_modified(|mode| {
                if !matches!(mode, Mode::Queued) {
                    return false;
                }
                *mode = Mode::Running { _permit: permit };
                true
            });
            if admitted
                && let Some(snapshot) = super::store::live_snapshot(self.job_id)
                && snapshot.status == InstallJobStatus::Running
            {
                emit_install_job(&snapshot).await?;
            }
        }
    }

    pub(super) async fn finish_work(&self) -> crate::Result<()> {
        loop {
            self.checkpoint().await?;
            if self.mode.send_if_modified(|mode| {
                if !matches!(mode, Mode::Running { .. }) {
                    return false;
                }
                *mode = Mode::Finishing;
                true
            }) {
                return Ok(());
            }
        }
    }

    pub(super) fn finish_failed(&self) {
        self.mode.send_modify(|mode| {
            if !matches!(mode, Mode::Canceling) {
                *mode = Mode::Finishing;
            }
        });
    }
}

pub(super) struct Registration {
    pub control: Arc<InstallControl>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        CONTROLS.lock().remove(&self.control.job_id);
        self.control.finished.cancel();
    }
}

pub(super) fn register(
    job_id: Uuid,
    slots: Arc<Semaphore>,
) -> crate::Result<Registration> {
    let mut controls = CONTROLS.lock();
    let Entry::Vacant(entry) = controls.entry(job_id) else {
        anyhow::bail!(crate::ErrorKind::InputError(
            "install job is already active".to_string()
        ));
    };
    let control = Arc::new(InstallControl {
        job_id,
        instance_id: OnceLock::new(),
        finished: CancellationToken::new(),
        slots,
        admission: tokio::sync::Mutex::new(()),
        mode: watch::channel(Mode::Preparing).0,
    });
    entry.insert(control.clone());
    Ok(Registration { control })
}

pub(super) fn for_instance(instance_id: &str) -> Option<Arc<InstallControl>> {
    CONTROLS
        .lock()
        .values()
        .find(|control| control.targets(instance_id))
        .cloned()
}

pub(super) fn get(job_id: Uuid) -> Option<Arc<InstallControl>> {
    CONTROLS.lock().get(&job_id).cloned()
}

pub(super) fn set_controls(job_id: Uuid, snapshot: &mut InstallJobSnapshot) {
    let control = get(job_id);
    let mode = control.as_ref().map(|control| control.mode.borrow());
    if matches!(mode.as_deref(), Some(Mode::Queued)) {
        snapshot.status = InstallJobStatus::Queued;
    }
    snapshot.paused = matches!(mode.as_deref(), Some(Mode::Paused));
    snapshot.canceling = matches!(mode.as_deref(), Some(Mode::Canceling));
    snapshot.can_pause = matches!(
        mode.as_deref(),
        Some(Mode::Queued | Mode::Running { .. } | Mode::Paused)
    );
    snapshot.can_cancel =
        snapshot.can_pause || matches!(mode.as_deref(), Some(Mode::Preparing));
}

pub(crate) fn is_install() -> bool {
    CURRENT_INSTALL.try_with(|_| ()).is_ok()
}

pub(super) async fn checkpoint(job_id: Uuid) -> crate::Result<()> {
    if let Some(control) = get(job_id) {
        control.checkpoint().await?;
    }
    Ok(())
}

fn unavailable() -> crate::Error {
    crate::ErrorKind::InputError(
        "install job is no longer controllable".to_string(),
    )
    .into()
}

fn canceled() -> crate::Error {
    crate::ErrorKind::InputError("install was canceled".to_string()).into()
}

/// Stops polling a transfer on pause so the caller can release its resources.
pub(crate) async fn until_paused<F: Future>(
    future: F,
) -> crate::Result<Option<F::Output>> {
    let Ok(mut mode) =
        CURRENT_INSTALL.try_with(|control| control.mode.subscribe())
    else {
        return Ok(Some(future.await));
    };
    tokio::select! {
        biased;
        change = mode.wait_for(|mode| !mode.can_run()) => {
            match &*change.map_err(|_| unavailable())? {
                Mode::Canceling => Err(canceled()),
                Mode::Finishing => Err(unavailable()),
                _ => Ok(None),
            }
        }
        output = future => Ok(Some(output)),
    }
}

/// Release a shared resource on pause, leaving the work free to finish
/// pending writes or wait at its own checkpoint.
pub(crate) async fn release_on_pause<T, R>(
    guard: &mut Option<T>,
    work: impl Future<Output = crate::Result<R>>,
) -> crate::Result<R> {
    let mut work = std::pin::pin!(work);
    if let Some(result) = until_paused(&mut work).await? {
        return result;
    }
    *guard = None;
    work.await
}

/// Wait for a job slot before joining a shared resource's queue.
pub(crate) async fn acquire<F: Future>(
    acquire: impl Fn() -> F,
) -> crate::Result<F::Output> {
    loop {
        if let Ok(control) = CURRENT_INSTALL.try_with(Clone::clone) {
            control.checkpoint().await?;
        }
        if let Some(output) = until_paused(acquire()).await? {
            return Ok(output);
        }
    }
}
