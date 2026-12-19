use parking_lot::Mutex as SyncMutex;
use std::collections::HashMap;
use std::sync::{Arc, Weak};
use tokio::sync::{Mutex, OwnedMutexGuard};

type Locks = SyncMutex<HashMap<String, Weak<Mutex<()>>>>;

/// Serializes concurrent changes per instance.
#[derive(Default)]
pub(crate) struct InstanceLocks {
    /// Serializes filesystem reconciliation and content mutations per instance.
    content: Locks,
    install: Locks,
    screenshots: Locks,
    /// Serializes shared instance attachment and recipient mutations per instance.
    shared: Locks,
    /// Serializes relinking local instances to a shared instance, keyed by
    /// the shared instance's ID, so it never gets two owner instances.
    relink: Locks,
}

impl InstanceLocks {
    pub(crate) async fn lock_content(
        &self,
        instance_id: &str,
    ) -> OwnedMutexGuard<()> {
        lock(&self.content, instance_id).await
    }

    pub(crate) async fn lock_install(
        &self,
        instance_id: &str,
    ) -> OwnedMutexGuard<()> {
        lock(&self.install, instance_id).await
    }

    pub(crate) async fn lock_screenshots(
        &self,
        instance_id: &str,
    ) -> OwnedMutexGuard<()> {
        lock(&self.screenshots, instance_id).await
    }

    pub(crate) async fn lock_shared(
        &self,
        instance_id: &str,
    ) -> OwnedMutexGuard<()> {
        lock(&self.shared, instance_id).await
    }

    pub(crate) async fn lock_relink(
        &self,
        shared_instance_id: &str,
    ) -> OwnedMutexGuard<()> {
        lock(&self.relink, shared_instance_id).await
    }
}

/// Holders and queued waiters share the same lock, even during instance deletion.
async fn lock(locks: &Locks, id: &str) -> OwnedMutexGuard<()> {
    let lock = {
        let mut locks = locks.lock();
        if let Some(lock) = locks.get(id).and_then(Weak::upgrade) {
            lock
        } else {
            if locks.len() == locks.capacity() {
                locks.retain(|_, lock| lock.strong_count() > 0);
            }
            let lock = Arc::new(Mutex::new(()));
            locks.insert(id.to_owned(), Arc::downgrade(&lock));
            lock
        }
    };
    lock.lock_owned().await
}
