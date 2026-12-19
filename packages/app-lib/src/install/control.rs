use super::model::InstallJobSnapshot;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, LazyLock, OnceLock};
use tokio::sync::{Semaphore, SemaphorePermit, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

static CONTROLS: LazyLock<Mutex<HashMap<Uuid, Arc<InstallControl>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

tokio::task_local! {
    pub(crate) static CURRENT_INSTALL: Arc<InstallControl>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Preparing,
    Running,
    Paused,
    Canceling,
    Finishing,
}

#[derive(Debug)]
pub(crate) struct InstallControl {
    pub(super) job_id: Uuid,
    instance_id: OnceLock<String>,
    pub(super) finished: CancellationToken,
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

    fn transition(&self, from: Mode, to: Mode) -> bool {
        self.mode.send_if_modified(|mode| {
            if *mode != from {
                return false;
            }
            *mode = to;
            true
        })
    }

    pub(super) fn finish_preparation(&self) {
        self.transition(Mode::Preparing, Mode::Running);
    }

    pub(super) fn set_paused(&self, paused: bool) -> crate::Result<()> {
        let next = if paused { Mode::Paused } else { Mode::Running };
        let mut accepted = false;
        self.mode.send_if_modified(|mode| {
            accepted = matches!(mode, Mode::Running | Mode::Paused);
            if !accepted || *mode == next {
                return false;
            }
            *mode = next;
            true
        });
        accepted.then_some(()).ok_or_else(unavailable)
    }

    pub(super) fn cancel(&self) -> crate::Result<()> {
        let accepted = self.mode.send_if_modified(|mode| {
            if *mode == Mode::Finishing {
                return false;
            }
            *mode = Mode::Canceling;
            true
        });
        accepted.then_some(()).ok_or_else(unavailable)
    }

    pub(super) fn is_canceling(&self) -> bool {
        *self.mode.borrow() == Mode::Canceling
    }

    /// Pausing a queued job withdraws its request for a slot.
    pub(super) async fn acquire_permit<'a>(
        &self,
        slots: &'a Semaphore,
    ) -> crate::Result<SemaphorePermit<'a>> {
        let mut mode = self.mode.subscribe();
        loop {
            Self::wait_while_paused(&mut mode).await?;
            tokio::select! {
                biased;
                _ = mode.changed() => continue,
                permit = slots.acquire() => return Ok(permit?),
            }
        }
    }

    pub(crate) async fn checkpoint(&self) -> crate::Result<()> {
        Self::wait_while_paused(&mut self.mode.subscribe()).await
    }

    async fn wait_while_paused(
        mode: &mut watch::Receiver<Mode>,
    ) -> crate::Result<()> {
        let current = *mode
            .wait_for(|mode| *mode != Mode::Paused)
            .await
            .map_err(|_| unavailable())?;
        match current {
            Mode::Canceling => Err(canceled()),
            Mode::Finishing => Err(unavailable()),
            _ => Ok(()),
        }
    }

    async fn canceled(&self) {
        let _ = self
            .mode
            .subscribe()
            .wait_for(|mode| *mode == Mode::Canceling)
            .await;
    }

    pub(super) async fn finish_work(&self) -> crate::Result<()> {
        loop {
            self.checkpoint().await?;
            if self.transition(Mode::Running, Mode::Finishing) {
                return Ok(());
            }
        }
    }

    pub(super) fn finish_failed(&self) {
        self.mode.send_modify(|mode| {
            if *mode != Mode::Canceling {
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

pub(super) fn register(job_id: Uuid) -> crate::Result<Registration> {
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
    let mode = get(job_id).map(|control| *control.mode.borrow());
    snapshot.paused = mode == Some(Mode::Paused);
    snapshot.canceling = mode == Some(Mode::Canceling);
    snapshot.can_pause = matches!(mode, Some(Mode::Running | Mode::Paused));
    snapshot.can_cancel = snapshot.can_pause;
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

/// Boxes the download before polling so cancellation does not inherit its size.
pub(crate) fn download_step<F: std::future::Future>(
    future: F,
) -> impl std::future::Future<Output = crate::Result<F::Output>> {
    let future = Box::pin(future);
    async move {
        let Ok(control) = CURRENT_INSTALL.try_with(Clone::clone) else {
            return Ok(future.await);
        };
        control.checkpoint().await?;
        tokio::select! {
            biased;
            () = control.canceled() => Err(canceled()),
            output = future => {
                control.checkpoint().await?;
                Ok(output)
            }
        }
    }
}
