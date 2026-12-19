//! On-demand refresh of persistent filesystem indexes. Unindexed resources
//! (directory listings, logs and worlds) are read directly by their consumers.
use super::InstanceScreenshot;
use crate::ErrorKind;
use crate::event::{InstancePayloadType, emit::emit_instance};
use crate::state::instances::{adapters::sqlite::instance_rows, commands};
use crate::state::{Instance, InstanceFile, InstanceInstallStage, State};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::OnceCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    Content,
    Screenshots,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefreshTrigger {
    View,
    Manual,
    Mutation,
    Launch,
    Installation,
}

#[derive(Default)]
pub(crate) struct Scans {
    deferred: DashMap<String, Vec<Resource>>,
    packs: SingleFlight<()>,
    pub(super) screenshots: SingleFlight<(Vec<InstanceScreenshot>, bool)>,
    pub(crate) content: SingleFlight<(Vec<InstanceFile>, bool)>,
    pub(crate) worlds: SingleFlight<Vec<crate::worlds::World>>,
}

impl Scans {
    pub(crate) fn defer_if_installing(
        &self,
        instance: &Instance,
        resource: Resource,
    ) -> bool {
        if !instance.install_stage.is_installing() {
            return false;
        }
        let mut pending = self.deferred.entry(instance.id.clone()).or_default();
        if !pending.contains(&resource) {
            pending.push(resource);
        }
        true
    }

    pub(crate) fn forget(&self, id: &str) {
        self.deferred.remove(id);
    }

    pub(crate) async fn installation_finished(&self, id: &str) {
        let Some((_, resources)) = self.deferred.remove(id) else {
            return;
        };
        self.content.invalidate(id);
        self.screenshots.invalidate(id);
        for resource in resources {
            let request = [resource];
            let refresh = reconcile(id, &request, RefreshTrigger::Installation);
            match Box::pin(refresh).await {
                Ok(changed) if changed.is_empty() => continue,
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(instance_id = id, ?resource, %error, "Deferred file refresh failed");
                    continue;
                }
            }
            let event = match resource {
                Resource::Content => InstancePayloadType::Synced,
                Resource::Screenshots => {
                    InstancePayloadType::ScreenshotsUpdated
                }
            };
            let _ = emit_instance(id, event).await;
        }
    }

    pub(super) async fn screenshots_protected(
        &self,
        id: &str,
        state: &State,
    ) -> crate::Result<bool> {
        let instance = instance_rows::get_instance_by_id(id, &state.pool)
            .await?
            .ok_or_else(|| {
                ErrorKind::InputError("unknown instance".to_owned())
            })?;
        Ok(self.defer_if_installing(&instance, Resource::Screenshots))
    }
}

/// Shares only in-flight work. A cancelled initializer leaves an empty cell
/// which another caller can initialize, never a cached or partial snapshot.
#[derive(Default)]
pub(crate) struct SingleFlight<T>(DashMap<String, Arc<OnceCell<T>>>);

impl<T: Clone> SingleFlight<T> {
    /// A scan started before a write cannot serve as its post-write refresh.
    fn invalidate(&self, id: &str) {
        self.0.remove(id);
    }

    pub(crate) async fn run<F: Future<Output = crate::Result<T>>>(
        &self,
        id: &str,
        resource: &'static str,
        scan: impl FnOnce() -> F,
    ) -> crate::Result<T> {
        let cell = self.0.entry(id.to_owned()).or_default().clone();
        let data = cell
            .get_or_try_init(|| async {
                let start = std::time::Instant::now();
                let result = scan().await;
                tracing::debug!(
                    instance_id = id,
                    resource,
                    scans = 1,
                    elapsed_ms = start.elapsed().as_millis(),
                    success = result.is_ok(),
                    "Scanned instance"
                );
                result
            })
            .await;
        self.0.remove_if(id, |_, entry| Arc::ptr_eq(entry, &cell));
        data?;
        Ok(Arc::unwrap_or_clone(cell)
            .into_inner()
            .expect("initialized scan"))
    }
}

/// Refreshes the requested indexes and returns only those with committed changes.
#[tracing::instrument(level = "debug")]
pub async fn reconcile(
    instance_id: &str,
    resources: &[Resource],
    trigger: RefreshTrigger,
) -> crate::Result<Vec<Resource>> {
    let state = State::get().await?;
    let instance = instance_rows::get_instance_by_id(instance_id, &state.pool)
        .await?
        .ok_or_else(|| ErrorKind::InputError("unknown instance".to_owned()))?;
    let mut changed = Vec::new();
    if resources.contains(&Resource::Content) {
        if matches!(trigger, RefreshTrigger::Mutation | RefreshTrigger::Launch)
        {
            state.scans.content.invalidate(instance_id);
        }
        let (_, updated) =
            commands::sync_with_changes(&instance, &state).await?;
        if updated {
            changed.push(Resource::Content);
        }
        if instance.install_stage == InstanceInstallStage::Installed
            && matches!(
                trigger,
                RefreshTrigger::View
                    | RefreshTrigger::Manual
                    | RefreshTrigger::Mutation
            )
            && let Some(metadata) =
                crate::state::get_instance(instance_id, &state.pool).await?
            && metadata.synced_options.resource_packs
            && super::get_global_synced_options().await?.resource_packs
        {
            state
                .scans
                .packs
                .run(instance_id, "resource_packs", || async {
                    let _guard = state.synced_options.lock().await;
                    super::capture_sources(
                        &state,
                        &[crate::state::SyncedOption::ResourcePacks],
                    )
                    .await?;
                    super::synced_packs::queue_indexed(
                        instance_id,
                        state.clone(),
                    );
                    Ok(())
                })
                .await?;
        }
    }
    if resources.contains(&Resource::Screenshots) {
        if matches!(trigger, RefreshTrigger::Mutation) {
            state.scans.screenshots.invalidate(instance_id);
        }
        let source = instance_rows::get_instance_screenshot_source(
            instance_id,
            &state.pool,
        )
        .await?
        .ok_or_else(|| ErrorKind::InputError("unknown instance".to_owned()))?;
        if super::screenshots::list_source_screenshots(&state, &source)
            .await?
            .1
        {
            changed.push(Resource::Screenshots);
        }
    }
    tracing::debug!(?changed, ?trigger, "Reconciled instance");
    Ok(changed)
}
