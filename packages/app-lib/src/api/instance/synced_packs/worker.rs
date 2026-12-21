use super::super::synced_options::{
    get_global_options, instance_dir, instance_is_running,
};
use super::PackLibrary;
use super::storage::{read_library, write_library};
use crate::ErrorKind;
use crate::state::instances::adapters::{filesystem, sqlite::content_rows};
use crate::state::instances::commands::ContentReadMode;
use crate::state::{InstanceMetadata, State};
use crate::util::io;
use anyhow::{Context, bail};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::future::Future;
use std::io::ErrorKind as IoErrorKind;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::{MutexGuard, oneshot};
use tokio::time::Instant;

#[derive(Default)]
struct Queue {
    instances: BTreeMap<String, ContentReadMode>,
    waiters:
        BTreeMap<String, Vec<oneshot::Sender<Result<(), Arc<crate::Error>>>>>,
    retry_at: BTreeMap<String, Instant>,
    all: bool,
    running: bool,
}

impl Queue {
    fn reconcile(&mut self, id: String) {
        self.instances.insert(id, ContentReadMode::Reconcile);
    }
}

#[derive(Default)]
pub(crate) struct PackSyncWorker {
    queue: Mutex<Queue>,
    pub(super) revision: AtomicU64,
}

pub(crate) fn queue_reconciliation(instance_id: &str) {
    if let Some(state) = State::get_if_initialized() {
        state
            .synced_options
            .packs
            .queue
            .lock()
            .reconcile(instance_id.to_owned());
        start(state);
    }
}

pub(in crate::api::instance) fn queue_indexed(
    instance_id: &str,
    state: Arc<State>,
) {
    state
        .synced_options
        .packs
        .queue
        .lock()
        .instances
        .entry(instance_id.to_owned())
        .or_insert(ContentReadMode::Indexed);
    start(state);
}

pub(super) fn queue_all() {
    if let Some(state) = State::get_if_initialized() {
        state.synced_options.packs.queue.lock().all = true;
        start(state);
    }
}

pub(crate) async fn flush(instance_id: &str) -> Result<(), Arc<crate::Error>> {
    let state = State::get().await?;
    let (sender, receiver) = oneshot::channel();
    {
        let mut queue = state.synced_options.packs.queue.lock();
        if let Some(retry_at) = queue.retry_at.get(instance_id) {
            let remaining = retry_at.saturating_duration_since(Instant::now());
            if !remaining.is_zero() {
                return Err(Arc::new(
                    ErrorKind::RateLimited {
                        retry_in: remaining,
                    }
                    .into(),
                ));
            }
        }
        queue.reconcile(instance_id.to_owned());
        queue
            .waiters
            .entry(instance_id.to_owned())
            .or_default()
            .push(sender);
    }
    start(state);
    receiver
        .await
        .context("pack sync worker stopped before completing the request")?
}

fn start(state: Arc<State>) {
    {
        let mut queue = state.synced_options.packs.queue.lock();
        if queue.running {
            return;
        }
        queue.running = true;
    }
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            let all = std::mem::take(
                &mut state.synced_options.packs.queue.lock().all,
            );
            if all {
                match crate::state::list_instances(&state.pool).await {
                    Ok(instances) => {
                        let mut queue = state.synced_options.packs.queue.lock();
                        for metadata in instances {
                            queue.reconcile(metadata.instance.id);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(
                            "Could not enumerate pack sync targets: {error}"
                        );
                        state.synced_options.packs.queue.lock().all = true;
                        tokio::time::sleep(std::time::Duration::from_secs(1))
                            .await;
                    }
                }
            }
            let (instance_id, read_mode, mut pending) = {
                let mut queue = state.synced_options.packs.queue.lock();
                let next = queue
                    .waiters
                    .keys()
                    .chain(queue.instances.keys())
                    .find(|id| !queue.retry_at.contains_key(*id))
                    .cloned();
                let Some(instance_id) = next else {
                    if queue.all {
                        continue;
                    }
                    queue.running = false;
                    break;
                };
                let read_mode = queue
                    .instances
                    .remove(&instance_id)
                    .unwrap_or(ContentReadMode::Reconcile);
                let pending =
                    queue.waiters.remove(&instance_id).unwrap_or_default();
                (instance_id, read_mode, pending)
            };
            let result = super::reconciliation::run_queued(
                &instance_id,
                read_mode,
                &state,
            )
            .await
            .map_err(Arc::new);
            if let Err(error) = &result {
                match error.downcast_ref::<crate::ErrorKind>() {
                    Some(crate::ErrorKind::PackSyncChanged) => {
                        let mut queue = state.synced_options.packs.queue.lock();
                        queue.reconcile(instance_id.clone());
                        if !pending.is_empty() {
                            queue
                                .waiters
                                .entry(instance_id)
                                .or_default()
                                .extend(pending);
                        }
                        continue;
                    }
                    Some(crate::ErrorKind::RateLimited { retry_in }) => {
                        let retry_at = Instant::now()
                            + (*retry_in).max(Duration::from_secs(1));
                        {
                            let mut queue =
                                state.synced_options.packs.queue.lock();
                            queue.reconcile(instance_id.clone());
                            queue
                                .retry_at
                                .insert(instance_id.clone(), retry_at);
                            pending.extend(
                                queue
                                    .waiters
                                    .remove(&instance_id)
                                    .unwrap_or_default(),
                            );
                        }
                        let state = state.clone();
                        tokio::spawn(async move {
                            tokio::time::sleep_until(retry_at).await;
                            state
                                .synced_options
                                .packs
                                .queue
                                .lock()
                                .retry_at
                                .remove(&instance_id);
                            start(state);
                        });
                    }
                    _ => tracing::warn!(
                        "Could not reconcile synced packs for {instance_id}: {error}"
                    ),
                }
            }
            for sender in pending {
                let _ = sender.send(result.clone());
            }
        }
    });
}

/// Releases the canonical-state lock for preparation and rejects outdated results.
pub(super) struct Preparation<'a> {
    state: &'a State,
    guard: Option<MutexGuard<'a, ()>>,
    metadata: &'a InstanceMetadata,
}

impl<'a> Preparation<'a> {
    pub(super) async fn new(
        state: &'a State,
        metadata: &'a InstanceMetadata,
    ) -> Self {
        Self {
            state,
            metadata,
            guard: Some(state.synced_options.lock().await),
        }
    }

    pub(super) async fn run<T>(
        &mut self,
        library: &PackLibrary,
        work: impl Future<Output = crate::Result<T>>,
    ) -> crate::Result<T> {
        write_library(library, self.state).await?;
        let revision = self
            .state
            .synced_options
            .packs
            .revision
            .load(Ordering::Acquire);
        self.validate_metadata().await?;
        let before = fingerprint(self.metadata, self.state).await?;
        self.guard.take();
        let result = work.await;
        self.guard = Some(self.state.synced_options.lock().await);
        self.validate_metadata().await?;
        if self
            .state
            .synced_options
            .packs
            .revision
            .load(Ordering::Acquire)
            != revision
            || fingerprint(self.metadata, self.state).await? != before
        {
            bail!(ErrorKind::PackSyncChanged);
        }
        result
    }

    async fn validate_metadata(&self) -> crate::Result<()> {
        let current = crate::state::get_instance(
            &self.metadata.instance.id,
            &self.state.pool,
        )
        .await?;
        if current.as_ref().is_none_or(|current| {
            metadata_key(current) != metadata_key(self.metadata)
        }) {
            bail!(ErrorKind::PackSyncChanged);
        }
        Ok(())
    }

    pub(super) async fn library(&self) -> crate::Result<PackLibrary> {
        read_library(self.state).await
    }
}

fn metadata_key(metadata: &InstanceMetadata) -> serde_json::Value {
    let content_set = &metadata.applied_content_set;
    serde_json::json!([
        metadata.instance.path,
        metadata.instance.install_stage,
        content_set.id,
        content_set.source_kind,
        content_set.game_version,
        content_set.loader,
        content_set.loader_version,
        metadata.synced_options,
        super::super::projects::ensure_metadata_content_unlocked(metadata)
            .is_ok(),
    ])
}

async fn fingerprint(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<Vec<(String, String)>> {
    let directory = state.directories.instances_dir();
    let instance_path = metadata.instance.path.clone();

    let mut files = filesystem::scan_project_folders(
        &directory,
        &instance_path,
        std::iter::once(crate::state::ProjectType::ResourcePack),
    )
    .await?
    .into_iter()
    .map(|file| (file.relative_path, file.hash_cache_key))
    .collect::<Vec<_>>();

    let options = instance_dir(metadata, state).join("options.txt");

    match io::read(options).await {
        Ok(bytes) => {
            files.push(("options.txt".to_owned(), io::sha1_bytes(&bytes)))
        }
        Err(error) if error.kind() == IoErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    files.push((
        "global-options".to_owned(),
        serde_json::to_string(&get_global_options().await?)?,
    ));

    files.push((
        "running".to_owned(),
        instance_is_running(metadata, state).await?.to_string(),
    ));

    files.push((
        "pending".to_owned(),
        super::super::synced_options::pending::contains(
            &metadata.instance.id,
            crate::state::SyncedOption::ResourcePacks,
            state,
        )
        .await?
        .to_string(),
    ));

    for id in content_rows::get_locked_instance_file_ids(
        &metadata.instance.id,
        &state.pool,
    )
    .await?
    {
        files.push(("locked-file".to_owned(), id));
    }

    let entries = content_rows::get_content_entries(
        &metadata.applied_content_set.id,
        &state.pool,
    )
    .await?;

    for entry in entries {
        files.push((
            format!("source:{}", entry.id),
            format!("{:?}:{}", entry.file_id, entry.source_kind.as_str()),
        ));
    }

    files.sort();

    Ok(files)
}
