//! Only a running game needs live notifications. The last process dropping
//! its session closes the channel and releases both native watches.
use crate::State;
use crate::event::emit::emit_warning;
use crate::util::io;
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Weak};
use tokio::sync::{Notify, watch};

#[derive(Default)]
pub(crate) struct FileWatcher {
    sessions: parking_lot::Mutex<HashMap<String, Weak<watch::Sender<()>>>>,
}

impl FileWatcher {
    pub(crate) async fn session(
        &self,
        id: &str,
        root: std::path::PathBuf,
    ) -> Arc<watch::Sender<()>> {
        if let Some(session) =
            self.sessions.lock().get(id).and_then(Weak::upgrade)
        {
            return session;
        }
        let initial_reports = match reports(&root.join("crash-reports")).await {
            Ok(names) => Some(names),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Some(HashSet::new())
            }
            Err(error) => {
                tracing::warn!(instance_id = id, %error, "Cannot read existing crash reports");
                None
            }
        };
        let mut sessions = self.sessions.lock();
        if let Some(session) = sessions.get(id).and_then(Weak::upgrade) {
            return session;
        }
        sessions.retain(|_, session| session.strong_count() > 0);
        let (sender, receiver) = watch::channel(());
        let session = Arc::new(sender);
        sessions.insert(id.to_owned(), Arc::downgrade(&session));
        let id = id.to_owned();
        tokio::spawn(async move {
            if let Err(error) =
                monitor(&id, &root, initial_reports, receiver).await
            {
                tracing::warn!(instance_id = id, %error, "Live game notifications unavailable");
            }
        });
        session
    }

    pub(crate) fn settings_changed(&self) {
        for session in self.sessions.lock().values().filter_map(Weak::upgrade) {
            session.send_replace(());
        }
    }
}

fn is_write(event: &Event) -> bool {
    !matches!(event.kind, EventKind::Access(kind) if kind != AccessKind::Close(AccessMode::Write))
}

async fn subscribe(
    path: &Path,
    options: bool,
    signal: Arc<Notify>,
) -> Option<notify::RecommendedWatcher> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        subscribe_blocking(&path, options, signal)
    })
    .await
    .inspect_err(
        |error| tracing::warn!(%error, "Game watch registration failed"),
    )
    .ok()
    .flatten()
}

fn subscribe_blocking(
    path: &Path,
    options: bool,
    signal: Arc<Notify>,
) -> Option<notify::RecommendedWatcher> {
    let directory = path.to_owned();
    let canonical = io::canonicalize(path).ok();
    let result =
        notify::recommended_watcher(move |result: notify::Result<Event>| {
            match result {
                Ok(event)
                    if is_write(&event)
                        && event.paths.iter().any(|entry| {
                            let Some(parent) = entry.parent() else {
                                return false;
                            };
                            if parent != directory
                                && Some(parent) != canonical.as_deref()
                            {
                                return false;
                            }
                            if options {
                                entry
                                    .file_name()
                                    .is_some_and(|name| name == "options.txt")
                            } else {
                                entry
                                    .extension()
                                    .is_some_and(|ext| ext == "txt")
                            }
                        }) =>
                {
                    signal.notify_one()
                }
                Err(error) => tracing::warn!(%error, "Game watcher error"),
                _ => {}
            }
        })
        .and_then(|mut watcher| {
            watcher.watch(path, RecursiveMode::NonRecursive)?;
            Ok(watcher)
        });
    result
        .inspect_err(
            |error| tracing::warn!(%error, "Could not register game watch"),
        )
        .ok()
}

async fn reports(path: &Path) -> Result<HashSet<OsString>, io::IOError> {
    let mut entries = io::read_dir(path).await?;
    let mut names = HashSet::new();
    while let Some(entry) = entries.next_entry().await? {
        if entry.path().extension().is_some_and(|ext| ext == "txt") {
            names.insert(entry.file_name());
        }
    }
    Ok(names)
}

async fn monitor(
    id: &str,
    root: &Path,
    mut seen: Option<HashSet<OsString>>,
    mut session: watch::Receiver<()>,
) -> crate::Result<()> {
    let state = State::get().await?;
    let crash_dir = root.join("crash-reports");
    let crashes = Arc::new(Notify::new());
    let options = Arc::new(Notify::new());

    let crash_watch = if io::create_dir_all(&crash_dir).await.is_ok()
        && io::symlink_metadata(&crash_dir)
            .await
            .is_ok_and(|meta| meta.is_dir())
    {
        subscribe(&crash_dir, false, crashes.clone()).await
    } else {
        None
    };
    crashes.notify_one();
    let mut option_watch = None;
    loop {
        let Some(metadata) =
            crate::state::get_instance(id, &state.pool).await?
        else {
            return Ok(());
        };
        let global = crate::instance::get_global_synced_options().await?;
        let enabled = global.game_options
            && metadata.synced_options.game_options
            || global.resource_packs && metadata.synced_options.resource_packs;
        if enabled && option_watch.is_none() {
            option_watch = subscribe(root, true, options.clone()).await;
        } else if !enabled {
            option_watch = None;
        }
        tracing::debug!(
            instance_id = id,
            options = option_watch.is_some(),
            crashes = crash_watch.is_some(),
            "Watching running game"
        );
        loop {
            let finished = tokio::select! {
                result = session.changed() => match result {
                    Ok(()) => break,
                    Err(_) => true,
                },
                _ = crashes.notified() => false,
                _ = options.notified() => {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    if session.has_changed().is_ok()
                        && let Err(error) = crate::instance::capture_options_file(id).await
                    {
                        tracing::warn!(instance_id = id, %error, "Failed to capture game options");
                    }
                    continue;
                }
            };
            if let Ok(current) = reports(&crash_dir).await {
                if seen.as_ref().is_some_and(|seen| !current.is_subset(seen)) {
                    let _ = emit_warning(&format!("Instance {} has crashed! Visit the logs page to see a crash report.", metadata.instance.name)).await;
                }
                seen = Some(current);
            }
            if finished {
                tracing::debug!(instance_id = id, "Released game watches");
                return Ok(());
            }
        }
    }
}
