use crate::state::{InstanceMetadata, State};

#[tracing::instrument]
pub async fn get(instance_id: &str) -> crate::Result<Option<InstanceMetadata>> {
    let state = State::get().await?;
    crate::state::get_instance(instance_id, &state.pool).await
}

#[tracing::instrument]
pub async fn get_many(
    instance_ids: &[&str],
) -> crate::Result<Vec<InstanceMetadata>> {
    let state = State::get().await?;
    crate::state::get_instances_metadata(instance_ids, &state.pool).await
}

#[tracing::instrument]
pub async fn list() -> crate::Result<Vec<InstanceMetadata>> {
    let state = State::get().await?;
    if let Err(error) =
        crate::state::instances::recover_pending_instance_removals(&state).await
    {
        tracing::warn!("Pending instance removals deferred: {error:#}");
    }
    crate::state::list_instances(&state.pool).await
}

#[tracing::instrument]
pub async fn restore_trashed() -> crate::Result<Vec<String>> {
    let state = State::get().await?;
    crate::state::restore_trashed_instances(&state).await
}
