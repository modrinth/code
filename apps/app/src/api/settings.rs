use crate::api::Result;
use tauri::Runtime;
use theseus::prelude::*;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("settings")
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_set,
            settings_set_move_deleted_instances_to_trash,
            store_usage,
            store_cleanup,
            store_set_cache_limit,
            cancel_directory_change,
            default_app_directory,
            settings_sandbox_unavailable_reason,
            reset_analytics_installation_id
        ])
        .build()
}

#[tauri::command]
pub async fn default_app_directory() -> Result<std::path::PathBuf> {
    Ok(settings::default_app_directory().await?)
}

#[tauri::command]
pub async fn settings_sandbox_unavailable_reason() -> Result<Option<String>> {
    Ok(settings::sandbox_unavailable_reason().await?)
}

#[tauri::command]
pub async fn store_usage() -> Result<settings::StoreUsage> {
    Ok(settings::store_usage().await?)
}

#[tauri::command]
pub async fn store_cleanup() -> Result<u64> {
    Ok(settings::store_cleanup().await?)
}

#[tauri::command]
pub async fn store_set_cache_limit(bytes: u64) -> Result<()> {
    Ok(settings::store_set_cache_limit(bytes).await?)
}

// Get full settings
// invoke('plugin:settings|settings_get')
#[tauri::command]
pub async fn settings_get() -> Result<Settings> {
    let res = settings::get().await?;
    Ok(res)
}

// Set full settings
// invoke('plugin:settings|settings_set', settings)
#[tauri::command]
pub async fn settings_set(settings: Settings) -> Result<()> {
    settings::set(settings).await?;
    Ok(())
}

#[tauri::command]
pub async fn settings_set_move_deleted_instances_to_trash(
    enabled: bool,
) -> Result<()> {
    settings::set_move_deleted_instances_to_trash(enabled).await?;
    Ok(())
}

/// Replaces the analytics installation ID with a new random one and returns
/// it.
///
/// invoke('plugin:settings|reset_analytics_installation_id')
#[tauri::command]
pub async fn reset_analytics_installation_id() -> Result<uuid::Uuid> {
    Ok(theseus::analytics::reset_installation_id().await?)
}

#[tauri::command]
pub async fn cancel_directory_change<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<()> {
    let identifier = &app.config().identifier;
    settings::cancel_directory_change(identifier).await?;
    Ok(())
}
