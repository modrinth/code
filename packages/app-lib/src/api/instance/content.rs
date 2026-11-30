use crate::state::{
    CacheBehaviour, ContentFile, ContentItem, ContentSet, Dependency,
    InstanceInstallCandidate, InstanceInstallTarget, LinkedModpackInfo,
    ProjectType, State,
};
use dashmap::DashMap;
use std::collections::HashMap;

#[tracing::instrument]
pub async fn sync_content_files(
    instance_id: &str,
) -> crate::Result<Vec<crate::state::instances::InstanceFile>> {
    let state = State::get().await?;
    crate::state::sync_content_files(instance_id, &state).await
}

#[tracing::instrument]
pub async fn list_content_sets(
    instance_id: &str,
) -> crate::Result<Vec<ContentSet>> {
    let state = State::get().await?;
    crate::state::list_content_sets(instance_id, &state.pool).await
}

#[tracing::instrument]
pub async fn get_projects(
    instance_id: &str,
    cache_behaviour: Option<CacheBehaviour>,
) -> crate::Result<DashMap<String, ContentFile>> {
    let state = State::get().await?;
    crate::state::get_content_projects(
        instance_id,
        None,
        cache_behaviour,
        &state,
    )
    .await
}

#[tracing::instrument]
pub async fn get_installed_project_ids(
    instance_id: &str,
) -> crate::Result<Vec<String>> {
    let state = State::get().await?;
    crate::state::get_installed_project_ids_for_instance(
        instance_id,
        None,
        &state,
    )
    .await
}

#[tracing::instrument]
pub async fn get_install_candidates(
    project_id: &str,
    project_type: ProjectType,
    targets: Vec<InstanceInstallTarget>,
) -> crate::Result<Vec<InstanceInstallCandidate>> {
    let state = State::get().await?;
    crate::state::get_instance_install_candidates(
        project_id,
        project_type,
        &targets,
        &state.pool,
    )
    .await
}

#[tracing::instrument]
pub async fn get_content_items(
    instance_id: &str,
    cache_behaviour: Option<CacheBehaviour>,
) -> crate::Result<Vec<ContentItem>> {
    let state = State::get().await?;
    let mut timer =
        crate::util::timing::StageTimer::new("get_content_items", instance_id);
    let mut items = crate::state::list_indexed_content(
        instance_id,
        cache_behaviour,
        &state,
    )
    .await?;
    timer.mark("list_indexed_content");
    super::synced_packs::decorate_content(instance_id, &mut items, &state)
        .await?;
    timer.mark("decorate_content");
    Ok(items)
}

#[tracing::instrument]
pub async fn refresh_content_updates(instance_id: &str) -> crate::Result<()> {
    let state = State::get().await?;
    crate::state::refresh_content_updates(instance_id, &state).await
}

#[tracing::instrument]
pub async fn get_linked_modpack_content(
    instance_id: &str,
    cache_behaviour: Option<CacheBehaviour>,
) -> crate::Result<Vec<ContentItem>> {
    let state = State::get().await?;
    let mut timer = crate::util::timing::StageTimer::new(
        "get_linked_modpack_content",
        instance_id,
    );
    let items = crate::state::list_linked_modpack_content(
        instance_id,
        None,
        cache_behaviour,
        &state,
    )
    .await;
    timer.mark("total");
    items
}

#[tracing::instrument]
pub async fn get_linked_modpack_content_counts(
    instance_id: &str,
) -> crate::Result<HashMap<ProjectType, u32>> {
    let state = State::get().await?;
    let mut timer = crate::util::timing::StageTimer::new(
        "get_linked_modpack_content_counts",
        instance_id,
    );
    let counts =
        crate::state::count_linked_modpack_content(instance_id, &state).await;
    timer.mark("total");
    counts
}

#[tracing::instrument]
pub async fn get_dependencies_as_content_items(
    dependencies: Vec<Dependency>,
    cache_behaviour: Option<CacheBehaviour>,
) -> crate::Result<Vec<ContentItem>> {
    let state = State::get().await?;
    crate::state::dependencies_to_content_items(
        &dependencies,
        cache_behaviour,
        &state.pool,
        &state.api_semaphore,
    )
    .await
}

#[tracing::instrument]
pub async fn get_linked_modpack_info(
    instance_id: &str,
    cache_behaviour: Option<CacheBehaviour>,
) -> crate::Result<Option<LinkedModpackInfo>> {
    let state = State::get().await?;
    let mut timer = crate::util::timing::StageTimer::new(
        "get_linked_modpack_info",
        instance_id,
    );
    let info = crate::state::get_linked_modpack_info(
        instance_id,
        None,
        cache_behaviour,
        &state,
    )
    .await;
    timer.mark("total");
    info
}
