use crate::state::instances::adapters::sqlite::instance_rows;
use crate::state::{InstanceLink, InstanceMetadata, SyncedOption};
use crate::util::io;
use crate::{ErrorKind, State};
use anyhow::bail;
use quartz_nbt::NbtCompound;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::super::{synced_packs, synced_servers};
use super::command_history::{
    command_history_path, ensure_command_history,
    merge_command_history_from_instance, normalize_command_history,
    reconcile_command_history,
};
use super::files::{
    begin_checkpoint, detach_link, instance_dir, instance_is_running,
    instance_option_enabled, option_can_apply_while_running, read_nbt_file,
    safe_instance_id, sync_files_are_protected,
};
use super::hotbars::{
    HOTBAR_SCHEMA_VERSION, HotbarState, backup_shared_hotbars,
    empty_hotbar_root, ensure_hotbar, generated_hotbar_path, hotbar_family,
    hotbar_state_exists, increment_hotbar_revision,
    instance_hotbars_differ_from_synced, merge_hotbar_family,
    read_hotbar_state, reconcile_hotbar, write_hotbar_state,
};
use super::pending::{self, PendingAction, PendingChange};
use super::{COMMAND_HISTORY_FILE, HOTBAR_FILE};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncedOptionJoinAction {
    SeedShared,
    Attach,
    Merge,
    RequiresResolution,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct SyncedOptionJoinPreview {
    pub action: SyncedOptionJoinAction,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncedOptionJoinResolution {
    UseSynced,
    UseInstance,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct GlobalSyncedOptions {
    pub game_options: bool,
    pub command_history: bool,
    pub multiplayer_servers: bool,
    pub creative_hotbars: bool,
    pub screenshots: bool,
    #[serde(default)]
    pub resource_packs: bool,
    #[serde(default)]
    pub data_packs: bool,
}

impl GlobalSyncedOptions {
    pub fn get(self, option: SyncedOption) -> bool {
        if !option.is_available() {
            return false;
        }
        match option {
            SyncedOption::GameOptions => self.game_options,
            SyncedOption::CommandHistory => self.command_history,
            SyncedOption::MultiplayerServers => self.multiplayer_servers,
            SyncedOption::CreativeHotbars => self.creative_hotbars,
            SyncedOption::Screenshots => self.screenshots,
            SyncedOption::ResourcePacks => self.resource_packs,
            SyncedOption::DataPacks => self.data_packs,
        }
    }

    fn set(&mut self, option: SyncedOption, enabled: bool) {
        let enabled = enabled && option.is_available();
        match option {
            SyncedOption::GameOptions => self.game_options = enabled,
            SyncedOption::CommandHistory => self.command_history = enabled,
            SyncedOption::MultiplayerServers => {
                self.multiplayer_servers = enabled
            }
            SyncedOption::CreativeHotbars => self.creative_hotbars = enabled,
            SyncedOption::Screenshots => self.screenshots = enabled,
            SyncedOption::ResourcePacks => self.resource_packs = enabled,
            SyncedOption::DataPacks => self.data_packs = enabled,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncedOptionCapability {
    pub option: SyncedOption,
    pub supported: bool,
    pub disabled_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncedOptionsOverview {
    pub global_options: GlobalSyncedOptions,
    pub capabilities: Vec<SyncedOptionCapability>,
}

enum CapabilityStatus {
    Supported,
    Unsupported(String),
    Indeterminate(String),
}

pub async fn get_global_options() -> crate::Result<GlobalSyncedOptions> {
    let state = State::get().await?;
    get_global_options_with_state(&state).await
}

pub async fn get_initialized_options() -> crate::Result<GlobalSyncedOptions> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let mut options = GlobalSyncedOptions::default();

    for option in SyncedOption::ALL {
        options.set(option, canonical_exists(option, &state).await?);
    }

    Ok(options)
}

pub async fn get_synced_options_folder() -> crate::Result<PathBuf> {
    let state = State::get().await?;
    create_synced_directories(&state).await?;
    Ok(synced_options_path(&state))
}

async fn get_global_options_with_state(
    state: &State,
) -> crate::Result<GlobalSyncedOptions> {
    let mut options = GlobalSyncedOptions::default();
    let rows = sqlx::query!(
        r#"
		SELECT feature, globally_enabled AS "globally_enabled!: bool"
		FROM sync_feature_settings
		"#,
    )
    .fetch_all(&state.pool)
    .await?;

    for row in rows {
        if let Some(option) = option_from_str(&row.feature) {
            options.set(option, row.globally_enabled);
        }
    }

    Ok(options)
}

pub async fn get_overview(
    instance_id: &str,
) -> crate::Result<SyncedOptionsOverview> {
    let state = State::get().await?;
    let global_options = get_global_options_with_state(&state).await?;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let mut capabilities = Vec::with_capacity(SyncedOption::ALL.len());

    for option in SyncedOption::ALL {
        capabilities.push(
            capability(&metadata, option, global_options.get(option), &state)
                .await,
        );
    }

    Ok(SyncedOptionsOverview {
        global_options,
        capabilities,
    })
}

pub async fn get_capabilities(
    instance_id: &str,
) -> crate::Result<Vec<SyncedOptionCapability>> {
    Ok(get_overview(instance_id).await?.capabilities)
}

async fn capability(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    global_enabled: bool,
    state: &State,
) -> SyncedOptionCapability {
    let status =
        capability_status(metadata, option, global_enabled, state).await;
    let (supported, disabled_reason) = match status {
        CapabilityStatus::Supported => (true, None),
        CapabilityStatus::Unsupported(reason)
        | CapabilityStatus::Indeterminate(reason) => (false, Some(reason)),
    };

    SyncedOptionCapability {
        option,
        supported,
        disabled_reason,
    }
}

async fn capability_status(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    global_enabled: bool,
    state: &State,
) -> CapabilityStatus {
    if !option.is_available() {
        return CapabilityStatus::Unsupported(
            "Data pack syncing is currently disabled.".to_string(),
        );
    }
    if !global_enabled {
        return CapabilityStatus::Unsupported(
            "This option is disabled in the app's synced options settings."
                .to_string(),
        );
    }
    if option == SyncedOption::MultiplayerServers
        && is_linked_server_project(&metadata.link)
    {
        return CapabilityStatus::Unsupported(
			"Multiplayer server syncing is unavailable for linked server-project instances."
				.to_string(),
		);
    }
    match version_capability(metadata, option, state).await {
        CapabilityStatus::Supported => CapabilityStatus::Supported,
        status => status,
    }
}

pub(in crate::api::instance) async fn instance_option_supported(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    global_enabled: bool,
    state: &State,
) -> bool {
    if pending::contains(&metadata.instance.id, option, state)
        .await
        .unwrap_or(true)
    {
        return false;
    }
    matches!(
        capability_status(metadata, option, global_enabled, state).await,
        CapabilityStatus::Supported
    )
}

async fn version_capability(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> CapabilityStatus {
    if matches!(
        option,
        SyncedOption::GameOptions
            | SyncedOption::Screenshots
            | SyncedOption::ResourcePacks
            | SyncedOption::DataPacks
    ) {
        return CapabilityStatus::Supported;
    }

    let game_version = &metadata.applied_content_set.game_version;
    let Ok((manifest, version_index)) =
        crate::launcher::resolve_minecraft_manifest(game_version, state).await
    else {
        return CapabilityStatus::Indeterminate(
			"This instance’s Minecraft version could not be verified, so syncing is unavailable."
				.to_string(),
		);
    };
    let cutoff_id = match option {
        SyncedOption::GameOptions
        | SyncedOption::ResourcePacks
        | SyncedOption::DataPacks => unreachable!(),
        // Mojang's manifest does not include Beta 1.8 Pre-release as a
        // separate entry, so b1.8 is the first resolvable version at that
        // boundary.
        SyncedOption::MultiplayerServers => "b1.8",
        SyncedOption::CreativeHotbars => "1.12",
        SyncedOption::CommandHistory => "1.20.2",
        SyncedOption::Screenshots => return CapabilityStatus::Supported,
    };
    let Some(cutoff) =
        manifest.versions.iter().find(|item| item.id == cutoff_id)
    else {
        return CapabilityStatus::Indeterminate(
			"This instance’s Minecraft version could not be verified, so syncing is unavailable."
				.to_string(),
		);
    };

    let version = &manifest.versions[version_index];
    let release_only_option = matches!(
        option,
        SyncedOption::CreativeHotbars | SyncedOption::CommandHistory
    );
    let is_supported_release = matches!(
        &version.ty,
        minecraft_meta_manifest::minecraft::VersionType::Release
    );

    if version.release_time >= cutoff.release_time
        && (!release_only_option || is_supported_release)
    {
        return CapabilityStatus::Supported;
    }

    CapabilityStatus::Unsupported(
		match option {
			SyncedOption::GameOptions | SyncedOption::ResourcePacks | SyncedOption::DataPacks => unreachable!(),
			SyncedOption::MultiplayerServers => {
				"Multiplayer server syncing requires Minecraft Beta 1.8 Pre-release or newer."
			}
			SyncedOption::CreativeHotbars => {
				"Saved creative hotbars require Minecraft 1.12 or newer."
			}
			SyncedOption::CommandHistory => {
				"Command history syncing requires Minecraft 1.20.2 or newer."
			}
			SyncedOption::Screenshots => unreachable!(),
		}
		.to_string(),
	)
}

pub async fn set_global_option(
    option: SyncedOption,
    enabled: bool,
    base_instance_id: Option<&str>,
) -> crate::Result<GlobalSyncedOptions> {
    if !option.is_available() {
        bail!(ErrorKind::InputError(
            "data pack syncing is currently disabled".to_string(),
        ));
    }
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    pending::cancel(option, None, &state).await?;
    let result =
        set_global_option_with_state(option, enabled, base_instance_id, &state)
            .await;
    state.file_watcher.settings_changed();
    result
}

async fn set_global_option_with_state(
    option: SyncedOption,
    enabled: bool,
    base_instance_id: Option<&str>,
    state: &State,
) -> crate::Result<GlobalSyncedOptions> {
    let initializing_game_options_from_base = enabled
        && option == SyncedOption::GameOptions
        && base_instance_id.is_some();
    if enabled
        && option != SyncedOption::Screenshots
        && let Some(base_instance_id) = base_instance_id
    {
        if option == SyncedOption::GameOptions {
            let source =
                crate::state::get_instance(base_instance_id, &state.pool)
                    .await?
                    .ok_or(ErrorKind::InputError(
                        "unknown sync source instance".to_string(),
                    ))?;
            match capability_status(&source, option, true, state).await {
                CapabilityStatus::Supported => {}
                CapabilityStatus::Unsupported(reason)
                | CapabilityStatus::Indeterminate(reason) => {
                    bail!(ErrorKind::InputError(reason));
                }
            }
            if sync_files_are_protected(&source) {
                return queue_source(&source, option, state).await;
            }
            seed_from_instance(&source, option, state).await?;
            complete_pending_source(base_instance_id, option, state).await?;
        } else {
            return enable_global_option_from_base(
                option,
                base_instance_id,
                state,
            )
            .await;
        }
    }

    if !initializing_game_options_from_base {
        set_global_option_enabled(option, enabled, state).await?;
    }

    let instances = match crate::state::list_instances(&state.pool).await {
        Ok(instances) => instances,
        Err(error) if option == SyncedOption::GameOptions => {
            tracing::warn!(
                "Game-settings sync changed, but participating instances could not be listed yet: {error}"
            );
            return get_global_options_with_state(state).await;
        }
        Err(error) => return Err(error),
    };
    for metadata in instances {
        if pending::contains(&metadata.instance.id, option, state).await? {
            continue;
        }
        if !enabled
            && matches!(
                option,
                SyncedOption::ResourcePacks | SyncedOption::DataPacks
            )
        {
            detach_option(&metadata, option, state).await?;
            continue;
        }
        let running = !option_can_apply_while_running(option)
            && instance_is_running(&metadata, state).await?;
        if sync_files_are_protected(&metadata) || running {
            continue;
        }
        let result = if !instance_option_enabled(&metadata, option) {
            detach_option(&metadata, option, state).await
        } else {
            match capability_status(&metadata, option, enabled, state).await {
                CapabilityStatus::Supported => {
                    reconcile_option(&metadata, option, state).await
                }
                CapabilityStatus::Unsupported(_) => {
                    detach_option(&metadata, option, state).await
                }
                CapabilityStatus::Indeterminate(_) => Ok(()),
            }
        };
        if let Err(error) = result {
            if option == SyncedOption::GameOptions {
                tracing::warn!(
                    "Game-settings sync changed, but {} could not be reconciled yet: {error}",
                    metadata.instance.id
                );
                continue;
            }
            return Err(error);
        }
    }

    get_global_options_with_state(state).await
}

async fn set_global_option_enabled(
    option: SyncedOption,
    enabled: bool,
    state: &State,
) -> crate::Result<()> {
    let option_name = option.as_str();
    sqlx::query!(
        "
		INSERT INTO sync_feature_settings
			(feature, globally_enabled, new_instance_default)
		VALUES (?, ?, 1)
		ON CONFLICT(feature) DO UPDATE SET
			globally_enabled = excluded.globally_enabled
		",
        option_name,
        enabled,
    )
    .execute(&state.pool)
    .await?;
    Ok(())
}

async fn enable_global_option_from_base(
    option: SyncedOption,
    base_instance_id: &str,
    state: &State,
) -> crate::Result<GlobalSyncedOptions> {
    let source = crate::state::get_instance(base_instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError(
            "unknown sync source instance".to_string(),
        ))?;
    match capability_status(&source, option, true, state).await {
        CapabilityStatus::Supported => {}
        CapabilityStatus::Unsupported(reason)
        | CapabilityStatus::Indeterminate(reason) => {
            bail!(ErrorKind::InputError(reason));
        }
    }
    if sync_files_are_protected(&source)
        || (!option_can_apply_while_running(option)
            && instance_is_running(&source, state).await?)
    {
        return queue_source(&source, option, state).await;
    }

    if matches!(
        option,
        SyncedOption::ResourcePacks | SyncedOption::DataPacks
    ) {
        seed_from_instance(&source, option, state).await?;
        complete_pending_source(base_instance_id, option, state).await?;
        instance_rows::set_instance_sync_preference(
            base_instance_id,
            option,
            true,
            &state.pool,
        )
        .await?;
        set_global_option_enabled(option, true, state).await?;
        synced_packs::schedule_reconciliation();
        return get_global_options_with_state(state).await;
    }

    let instances = crate::state::list_instances(&state.pool).await?;
    for metadata in &instances {
        if metadata.instance.id != base_instance_id
            && pending::contains(&metadata.instance.id, option, state).await?
        {
            continue;
        }
        if !instance_option_enabled(metadata, option) {
            continue;
        }
        let installing = sync_files_are_protected(metadata);
        if installing
            || (!option_can_apply_while_running(option)
                && instance_is_running(metadata, state).await?)
        {
            defer_option(metadata, option, state).await?;
            if option == SyncedOption::CommandHistory && !installing {
                detach_option(metadata, option, state).await?;
            }
            continue;
        }
        detach_option(metadata, option, state).await?;
    }
    if !instance_option_enabled(&source, option) {
        detach_option(&source, option, state).await?;
    }

    seed_from_instance(&source, option, state).await?;
    complete_pending_source(base_instance_id, option, state).await?;
    instance_rows::set_instance_sync_preference(
        base_instance_id,
        option,
        true,
        &state.pool,
    )
    .await?;
    set_global_option_enabled(option, true, state).await?;

    for metadata in crate::state::list_instances(&state.pool).await? {
        if pending::contains(&metadata.instance.id, option, state).await? {
            continue;
        }
        if sync_files_are_protected(&metadata)
            || (!option_can_apply_while_running(option)
                && instance_is_running(&metadata, state).await?)
        {
            continue;
        }
        if !instance_option_enabled(&metadata, option) {
            detach_option(&metadata, option, state).await?;
            continue;
        }
        match capability_status(&metadata, option, true, state).await {
            CapabilityStatus::Supported => {
                ensure_option(&metadata, option, state).await?
            }
            CapabilityStatus::Unsupported(_) => {
                detach_option(&metadata, option, state).await?
            }
            CapabilityStatus::Indeterminate(_) => {}
        }
    }

    get_global_options_with_state(state).await
}

async fn complete_pending_source(
    instance_id: &str,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    pending::remove(
        &PendingChange {
            instance_id: instance_id.to_string(),
            option,
            action: PendingAction::SelectSource,
        },
        state,
    )
    .await
}

async fn queue_source(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<GlobalSyncedOptions> {
    pending::save(
        PendingChange {
            instance_id: metadata.instance.id.clone(),
            option,
            action: PendingAction::SelectSource,
        },
        state,
    )
    .await?;
    instance_rows::set_instance_sync_preference(
        &metadata.instance.id,
        option,
        true,
        &state.pool,
    )
    .await?;
    set_global_option_enabled(option, true, state).await?;
    get_global_options_with_state(state).await
}

/// Pending checkpoints apply shared data without capturing the old local file.
async fn defer_option(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    let variants: &[&str] = match option {
        SyncedOption::CommandHistory | SyncedOption::MultiplayerServers => {
            &["default"]
        }
        SyncedOption::CreativeHotbars => &["legacy", "components"],
        SyncedOption::ResourcePacks | SyncedOption::DataPacks => {
            return synced_packs::detach(metadata, option, state).await;
        }
        SyncedOption::GameOptions | SyncedOption::Screenshots => return Ok(()),
    };
    for variant in variants {
        begin_checkpoint(
            &metadata.instance.id,
            option,
            variant,
            "",
            None,
            0,
            state,
        )
        .await?;
    }
    Ok(())
}

pub async fn set_instance_option(
    instance_id: &str,
    option: SyncedOption,
    enabled: bool,
    resolution: Option<SyncedOptionJoinResolution>,
) -> crate::Result<InstanceMetadata> {
    if !option.is_available() {
        bail!(ErrorKind::InputError(
            "data pack syncing is currently disabled".to_string(),
        ));
    }
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let previous_enabled = instance_option_enabled(&metadata, option);
    if previous_enabled == enabled {
        return Ok(metadata);
    }
    let global = get_global_options_with_state(&state).await?;
    let can_reconcile = !sync_files_are_protected(&metadata)
        && (option_can_apply_while_running(option)
            || !instance_is_running(&metadata, &state).await?);
    if enabled {
        let eligibility =
            capability(&metadata, option, global.get(option), &state).await;
        if !eligibility.supported {
            bail!(ErrorKind::InputError(
                eligibility.disabled_reason.unwrap_or_default(),
            ));
        }
        let action =
            instance_option_join_action(&metadata, option, &state).await?;
        if action == SyncedOptionJoinAction::RequiresResolution
            && resolution.is_none()
        {
            bail!(ErrorKind::InputError(
                "choose whether to use the synced hotbars or this instance's hotbars"
                    .to_string(),
            ));
        }
        if can_reconcile {
            pending::cancel(option, Some(instance_id), &state).await?;
            prepare_instance_join(&metadata, option, resolution, &state)
                .await?;
        } else {
            pending::save(
                PendingChange {
                    instance_id: instance_id.to_string(),
                    option,
                    action: PendingAction::Join { resolution },
                },
                &state,
            )
            .await?;
        }
    } else {
        pending::cancel(option, Some(instance_id), &state).await?;
    }

    instance_rows::set_instance_sync_preference(
        instance_id,
        option,
        enabled,
        &state.pool,
    )
    .await?;
    if can_reconcile {
        let result = if enabled {
            ensure_option(&metadata, option, &state).await
        } else {
            detach_option(&metadata, option, &state).await
        };
        if let Err(error) = result {
            if option == SyncedOption::GameOptions
                && let Err(rollback_error) =
                    instance_rows::set_instance_sync_preference(
                        instance_id,
                        option,
                        previous_enabled,
                        &state.pool,
                    )
                    .await
            {
                tracing::error!(
                    "Failed to roll back the game-settings sync preference for {instance_id}: {rollback_error}"
                );
            }
            return Err(error);
        }
    } else if !enabled
        && matches!(
            option,
            SyncedOption::ResourcePacks | SyncedOption::DataPacks
        )
    {
        detach_option(&metadata, option, &state).await?;
    }

    state.file_watcher.settings_changed();
    crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()).into())
}

pub async fn get_instance_option_join_preview(
    instance_id: &str,
    option: SyncedOption,
) -> crate::Result<SyncedOptionJoinPreview> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let global = get_global_options_with_state(&state).await?;
    let eligibility =
        capability(&metadata, option, global.get(option), &state).await;
    if !eligibility.supported {
        bail!(ErrorKind::InputError(
            eligibility.disabled_reason.unwrap_or_default(),
        ));
    }

    Ok(SyncedOptionJoinPreview {
        action: instance_option_join_action(&metadata, option, &state).await?,
    })
}

async fn instance_option_join_action(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<SyncedOptionJoinAction> {
    if !canonical_exists(option, state).await? {
        return Ok(SyncedOptionJoinAction::SeedShared);
    }
    Ok(match option {
        SyncedOption::GameOptions => SyncedOptionJoinAction::Attach,
        SyncedOption::CommandHistory | SyncedOption::MultiplayerServers => {
            SyncedOptionJoinAction::Merge
        }
        SyncedOption::CreativeHotbars => {
            if sync_files_are_protected(metadata)
                || instance_is_running(metadata, state).await?
                || instance_hotbars_differ_from_synced(metadata, state).await?
            {
                SyncedOptionJoinAction::RequiresResolution
            } else {
                SyncedOptionJoinAction::Attach
            }
        }
        SyncedOption::Screenshots
        | SyncedOption::ResourcePacks
        | SyncedOption::DataPacks => SyncedOptionJoinAction::Attach,
    })
}

async fn prepare_instance_join(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    resolution: Option<SyncedOptionJoinResolution>,
    state: &State,
) -> crate::Result<()> {
    let action = instance_option_join_action(metadata, option, state).await?;
    backup_instance_option_file(metadata, option, state).await?;
    match action {
        SyncedOptionJoinAction::SeedShared => {
            seed_from_instance(metadata, option, state).await?;
        }
        SyncedOptionJoinAction::Attach => {}
        SyncedOptionJoinAction::Merge => match option {
            SyncedOption::CommandHistory => {
                merge_command_history_from_instance(metadata, state).await?;
            }
            SyncedOption::MultiplayerServers => {
                synced_servers::merge_servers_from_instance(metadata, state)
                    .await?;
            }
            _ => unreachable!(),
        },
        SyncedOptionJoinAction::RequiresResolution => {
            if resolution == Some(SyncedOptionJoinResolution::UseInstance) {
                backup_shared_hotbars(state).await?;
                seed_from_instance(metadata, option, state).await?;
            }
        }
    }
    defer_option(metadata, option, state).await
}

async fn apply_pending_changes(state: &State) -> crate::Result<()> {
    for change in pending::read(state).await? {
        if !pending::read(state).await?.contains(&change) {
            continue;
        }
        let Some(metadata) =
            crate::state::get_instance(&change.instance_id, &state.pool)
                .await?
        else {
            pending::remove(&change, state).await?;
            continue;
        };
        let global = get_global_options_with_state(state).await?;
        if !global.get(change.option)
            || !instance_option_enabled(&metadata, change.option)
        {
            pending::remove(&change, state).await?;
            continue;
        }
        if sync_files_are_protected(&metadata)
            || (!option_can_apply_while_running(change.option)
                && instance_is_running(&metadata, state).await?)
        {
            continue;
        }
        let result = match change.action {
            PendingAction::SelectSource => set_global_option_with_state(
                change.option,
                true,
                Some(&change.instance_id),
                state,
            )
            .await
            .map(|_| ()),
            PendingAction::Join { resolution } => {
                if !matches!(
                    capability_status(&metadata, change.option, true, state)
                        .await,
                    CapabilityStatus::Supported
                ) {
                    continue;
                }
                match prepare_instance_join(
                    &metadata,
                    change.option,
                    resolution,
                    state,
                )
                .await
                {
                    Ok(()) => {
                        pending::remove(&change, state).await?;
                        ensure_option(&metadata, change.option, state).await
                    }
                    Err(error) => Err(error),
                }
            }
        };
        if let Err(error) = result {
            tracing::warn!(
                "Could not apply pending {:?} sync change for {}: {error}",
                change.option,
                change.instance_id,
            );
        }
    }
    Ok(())
}

/// Called under the shared settings lock. Only the requesting instance may
/// materialize shared values. Source checkpoints describe the bytes we read.
pub(crate) async fn capture_sources(
    state: &State,
    requested: &[SyncedOption],
) -> crate::Result<()> {
    let global = get_global_options_with_state(state).await?;
    if !requested.iter().any(|option| global.get(*option)) {
        return Ok(());
    }
    let mut instances = crate::state::list_instances(&state.pool).await?;
    instances.sort_by(|a, b| a.instance.id.cmp(&b.instance.id));
    let mut pack_sources = Vec::new();
    for metadata in &instances {
        if sync_files_are_protected(metadata) {
            continue;
        }
        for &option in requested {
            if option == SyncedOption::Screenshots
                || (option == SyncedOption::MultiplayerServers
                    && is_linked_server_project(&metadata.link))
                || !global.get(option)
                || !instance_option_enabled(metadata, option)
                || pending::contains(&metadata.instance.id, option, state)
                    .await?
            {
                continue;
            }
            let result = match option {
                SyncedOption::GameOptions => {
                    super::game_options::import_unsynced_instance_changes(
                        metadata, state,
                    )
                    .await
                    .map(|_| ())
                }
                SyncedOption::ResourcePacks => {
                    pack_sources.push(metadata);
                    continue;
                }
                SyncedOption::CommandHistory => {
                    super::command_history::capture_history(metadata, state)
                        .await
                }
                SyncedOption::CreativeHotbars => {
                    super::hotbars::sync_hotbar(metadata, state, false).await
                }
                SyncedOption::MultiplayerServers => {
                    synced_servers::sync_servers(metadata, state, false).await
                }
                SyncedOption::DataPacks | SyncedOption::Screenshots => continue,
            };
            if let Err(error) = result {
                tracing::warn!(instance_id = metadata.instance.id, ?option, %error, "Could not capture shared file");
            }
        }
    }
    if !pack_sources.is_empty()
        && let Err(error) =
            synced_packs::capture_peer_packs(&pack_sources, state).await
    {
        tracing::warn!(%error, "Could not capture shared packs");
    }
    Ok(())
}

pub(crate) fn prepare_launch(
    id: &str,
) -> impl Future<Output = crate::Result<()>> + Send + '_ {
    Box::pin(async move {
        let state = State::get().await?;
        let _guard = state.synced_options.lock().await;
        apply_pending_changes(&state).await?;
        let Some(target) = crate::state::get_instance(id, &state.pool).await?
        else {
            return Ok(());
        };
        if sync_files_are_protected(&target) {
            return Ok(());
        }
        let global = get_global_options_with_state(&state).await?;
        let requested = SyncedOption::ALL
            .into_iter()
            .filter(|option| {
                *option != SyncedOption::Screenshots
                    && global.get(*option)
                    && instance_option_enabled(&target, *option)
            })
            .collect::<Vec<_>>();
        capture_sources(&state, &requested).await?;
        for option in requested {
            if matches!(
                option,
                SyncedOption::CreativeHotbars
                    | SyncedOption::CommandHistory
                    | SyncedOption::MultiplayerServers
            ) && let Err(error) =
                reconcile_option(&target, option, &state).await
            {
                tracing::warn!(instance_id=id, ?option, %error, "Could not prepare shared file");
            }
        }
        Ok(())
    })
}

pub(crate) async fn recover_pending_options() -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    apply_pending_changes(&state).await
}

pub async fn reconcile_all() -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    create_synced_directories(&state).await?;
    apply_pending_changes(&state).await?;
    capture_sources(&state, &SyncedOption::ALL).await?;
    let instances = crate::state::list_instances(&state.pool).await?;
    for metadata in instances {
        if let Err(error) = reconcile_instance_with_state(
            &metadata,
            &state,
            ReconcileMode::Rebuild,
        )
        .await
        {
            tracing::warn!(
                "Failed to reconcile synced options for {}: {error}",
                metadata.instance.id
            );
        }
    }
    Ok(())
}

pub(crate) async fn monitor_persisted_processes() -> crate::Result<()> {
    let state = State::get().await?;
    let instance_ids =
        sqlx::query_scalar!("SELECT DISTINCT instance_id FROM processes",)
            .fetch_all(&state.pool)
            .await?;
    for instance_id in instance_ids {
        tokio::spawn(async move {
            let mut session = None;
            loop {
                let Ok(state) = State::get().await else {
                    break;
                };
                let Ok(Some(metadata)) =
                    crate::state::get_instance(&instance_id, &state.pool).await
                else {
                    break;
                };
                match instance_is_running(&metadata, &state).await {
                    Ok(true) => {
                        if session.is_none() {
                            session = Some(
                                state
                                    .file_watcher
                                    .session(
                                        &instance_id,
                                        instance_dir(&metadata, &state),
                                    )
                                    .await,
                            );
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(5))
                            .await;
                    }
                    Ok(false) => {
                        drop(session);
                        after_game_exit(&instance_id, &state).await;
                        break;
                    }
                    Err(error) => {
                        tracing::warn!(
                            "Failed to inspect the persisted process for {instance_id}: {error}"
                        );
                        tokio::time::sleep(std::time::Duration::from_secs(5))
                            .await;
                    }
                }
            }
        });
    }
    Ok(())
}

pub(crate) async fn after_game_exit(id: &str, state: &State) {
    if !matches!(
        crate::state::instance_has_running_process(id, state).await,
        Ok(false)
    ) {
        return;
    }
    if let Err(error) = capture_options_file(id).await {
        tracing::warn!(instance_id = id, %error, "Could not capture final game settings");
    }
    if let Err(error) = reconcile_instance(id).await {
        tracing::warn!(instance_id = id, %error, "Could not reconcile options after exit");
    }
}

/// Keeps reconciliation state on the heap so callers do not inherit its size.
pub fn reconcile_instance(
    instance_id: &str,
) -> impl Future<Output = crate::Result<()>> + Send + '_ {
    Box::pin(reconcile_instance_inner(instance_id))
}

async fn reconcile_instance_inner(instance_id: &str) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    apply_pending_changes(&state).await?;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    reconcile_instance_with_state(&metadata, &state, ReconcileMode::Normal)
        .await
}

pub(crate) async fn reconcile_instance_after_pack_update(
    instance_id: &str,
) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    reconcile_instance_with_state(&metadata, &state, ReconcileMode::PackUpdate)
        .await
}

pub(crate) async fn prepare_instance_update(
    instance_id: &str,
) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    if let Err(error) =
        synced_packs::prepare_instance_update(&metadata, &state).await
    {
        tracing::warn!(
            "The modpack update will continue, but resource-pack selection could not be prepared: {error}"
        );
    }
    for option in [
        SyncedOption::GameOptions,
        SyncedOption::CommandHistory,
        SyncedOption::CreativeHotbars,
        SyncedOption::MultiplayerServers,
    ] {
        if option == SyncedOption::GameOptions {
            if let Err(error) =
                super::game_options::prepare_instance_update_with_state(
                    &metadata, &state,
                )
                .await
            {
                tracing::warn!(
                    "The modpack update will continue, but options.txt could not be prepared for game-settings sync: {error}"
                );
            }
            continue;
        }
        if instance_option_enabled(&metadata, option) {
            detach_option(&metadata, option, &state).await?;
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
enum ReconcileMode {
    Normal,
    Rebuild,
    PackUpdate,
}

async fn reconcile_instance_with_state(
    metadata: &InstanceMetadata,
    state: &State,
    mode: ReconcileMode,
) -> crate::Result<()> {
    if mode != ReconcileMode::PackUpdate && sync_files_are_protected(metadata) {
        return Ok(());
    }
    let running = instance_is_running(metadata, state).await?;
    let global = get_global_options_with_state(state).await?;
    for option in SyncedOption::ALL {
        if pending::contains(&metadata.instance.id, option, state).await? {
            continue;
        }
        if running && !option_can_apply_while_running(option) {
            continue;
        }
        if !instance_option_enabled(metadata, option) {
            detach_option(metadata, option, state).await?;
            continue;
        }
        match capability_status(metadata, option, global.get(option), state)
            .await
        {
            CapabilityStatus::Supported => {
                if option == SyncedOption::GameOptions
                    && (mode != ReconcileMode::Rebuild || running)
                {
                    continue;
                }
                let result = reconcile_option(metadata, option, state).await;
                if let Err(error) = result {
                    if option == SyncedOption::GameOptions {
                        tracing::warn!(
                            "Game settings could not be reconciled for {}, continuing with the remaining synced options: {error}",
                            metadata.instance.id
                        );
                    } else {
                        return Err(error);
                    }
                }
            }
            CapabilityStatus::Unsupported(_) => {
                detach_option(metadata, option, state).await?
            }
            CapabilityStatus::Indeterminate(_) => {}
        }
    }
    Ok(())
}

async fn reconcile_option(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    match option {
        SyncedOption::GameOptions => {
            super::game_options::apply_instance_with_state(metadata, state)
                .await
        }
        SyncedOption::CommandHistory => {
            reconcile_command_history(metadata, state).await
        }
        SyncedOption::CreativeHotbars => {
            reconcile_hotbar(metadata, state).await
        }
        SyncedOption::MultiplayerServers => {
            synced_servers::reconcile_servers(metadata, state).await
        }
        SyncedOption::ResourcePacks | SyncedOption::DataPacks => {
            synced_packs::queue_reconciliation(&metadata.instance.id);
            Ok(())
        }
        SyncedOption::Screenshots => Ok(()),
    }
}

pub(crate) fn capture_options_file(
    instance_id: &str,
) -> impl Future<Output = crate::Result<()>> + Send + '_ {
    Box::pin(capture_options_file_inner(instance_id))
}

async fn capture_options_file_inner(instance_id: &str) -> crate::Result<()> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    apply_pending_changes(&state).await?;
    let metadata = crate::state::get_instance(instance_id, &state.pool).await?;
    let Some(metadata) = metadata else {
        return Ok(());
    };
    if sync_files_are_protected(&metadata) {
        return Ok(());
    }
    if option_participates(&metadata, SyncedOption::GameOptions, &state).await?
    {
        super::game_options::capture_instance_file_change(&metadata, &state)
            .await?;
    }
    if option_participates(&metadata, SyncedOption::ResourcePacks, &state)
        .await?
    {
        synced_packs::capture_resource_pack_selection_change(&metadata, &state)
            .await?;
    }
    Ok(())
}

pub fn synced_options_path(state: &State) -> PathBuf {
    state.directories.synced_options_dir()
}

pub(crate) async fn remove_generated_instance_files(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let instance_id = safe_instance_id(instance_id);
    for path in [
        synced_options_path(state)
            .join("hotbars/generated/legacy")
            .join(&instance_id),
        synced_options_path(state)
            .join("hotbars/generated/components")
            .join(&instance_id),
        synced_options_path(state)
            .join("servers/generated")
            .join(&instance_id),
    ] {
        if path.exists() {
            io::remove_dir_all(path).await?;
        }
    }
    Ok(())
}

pub(super) async fn create_synced_directories(
    state: &State,
) -> crate::Result<()> {
    for path in [
        synced_options_path(state),
        synced_options_path(state).join("hotbars/generated/legacy"),
        synced_options_path(state).join("hotbars/generated/components"),
        synced_options_path(state).join("servers/generated"),
    ] {
        io::create_dir_all(path).await?;
    }
    Ok(())
}

async fn backup_instance_option_file(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    let file_name = match option {
        SyncedOption::GameOptions => "options.txt",
        SyncedOption::CommandHistory => COMMAND_HISTORY_FILE,
        SyncedOption::CreativeHotbars => HOTBAR_FILE,
        SyncedOption::MultiplayerServers => "servers.dat",
        SyncedOption::Screenshots
        | SyncedOption::ResourcePacks
        | SyncedOption::DataPacks => return Ok(()),
    };
    let path = instance_dir(metadata, state).join(file_name);
    let directory = backup_directory(&metadata.instance.id, state);
    let destination = directory.join(file_name);
    let exists = io::commit(|fs| -> Result<_, io::IOError> {
        if !fs.exists(&path)? {
            return Ok(false);
        }
        fs.create_dir_all(&directory)?;
        Ok(true)
    })
    .await?;
    if exists {
        let temporary =
            io::write_batch(move |fs| fs.temporary_copy(&path, &directory))
                .await?;
        io::persist(temporary, &destination, false).await?;
    }
    Ok(())
}

fn backup_directory(owner: &str, state: &State) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    synced_options_path(state)
        .join("backups")
        .join(safe_instance_id(owner))
        .join(timestamp.to_string())
}

pub(super) async fn backup_bytes(
    owner: &str,
    file_name: &str,
    contents: &[u8],
    state: &State,
) -> crate::Result<()> {
    let path = backup_directory(owner, state).join(file_name);
    io::commit(|fs| fs.write_atomic(&path, contents)).await?;
    Ok(())
}

pub(super) async fn seed_from_instance(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    create_synced_directories(state).await?;
    let instance_dir = instance_dir(metadata, state);
    match option {
        SyncedOption::GameOptions => {
            super::game_options::initialize_from_source_instance(
                metadata, state,
            )
            .await?;
        }
        SyncedOption::CommandHistory => {
            let path = instance_dir.join(COMMAND_HISTORY_FILE);
            let contents = if path.exists() {
                String::from_utf8_lossy(&io::read(path).await?).into_owned()
            } else {
                String::new()
            };
            io::write(
                command_history_path(state),
                normalize_command_history(&contents),
            )
            .await?;
        }
        SyncedOption::CreativeHotbars => {
            let path = instance_dir.join(HOTBAR_FILE);
            let family = hotbar_family(metadata, state).await?;
            let root = if path.exists() {
                read_nbt_file(&path).await?
            } else {
                empty_hotbar_root()
            };
            let previous_state = read_hotbar_state(state).await?;
            let mut sync_state = HotbarState {
                schema_version: HOTBAR_SCHEMA_VERSION,
                revision: previous_state.revision,
                nbt: NbtCompound::new(),
            };
            let merge_base = empty_hotbar_root();
            if merge_hotbar_family(
                &mut sync_state.nbt,
                family,
                &merge_base,
                &root,
            ) {
                increment_hotbar_revision(&mut sync_state);
            }
            write_hotbar_state(state, &sync_state).await?;
        }
        SyncedOption::MultiplayerServers => {
            synced_servers::seed_servers(metadata, state).await?;
        }
        SyncedOption::ResourcePacks | SyncedOption::DataPacks => {
            synced_packs::seed_from_instance(metadata, option, state).await?;
        }
        SyncedOption::Screenshots => {}
    }
    Ok(())
}

async fn ensure_option(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    match option {
        SyncedOption::GameOptions => {
            super::game_options::apply_instance_with_state(metadata, state)
                .await
        }
        SyncedOption::CommandHistory => {
            ensure_command_history(metadata, state).await
        }
        SyncedOption::CreativeHotbars => ensure_hotbar(metadata, state).await,
        SyncedOption::MultiplayerServers => {
            synced_servers::ensure_servers(metadata, state).await
        }
        SyncedOption::ResourcePacks | SyncedOption::DataPacks => {
            synced_packs::queue_reconciliation(&metadata.instance.id);
            Ok(())
        }
        SyncedOption::Screenshots => Ok(()),
    }
}

async fn detach_option(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<()> {
    let instance_dir = instance_dir(metadata, state);
    match option {
        SyncedOption::GameOptions => {
            super::game_options::detach_instance(metadata, state).await
        }
        SyncedOption::CommandHistory => {
            detach_link(
                &command_history_path(state),
                &instance_dir.join(COMMAND_HISTORY_FILE),
                state,
            )
            .await
        }
        SyncedOption::CreativeHotbars => {
            let target = instance_dir.join(HOTBAR_FILE);
            let family = hotbar_family(metadata, state).await.ok();
            let source = family
                .map(|family| {
                    generated_hotbar_path(state, family, &metadata.instance.id)
                })
                .unwrap_or_else(|| target.clone());
            detach_link(&source, &target, state).await
        }
        SyncedOption::MultiplayerServers => {
            synced_servers::detach_servers(metadata, state).await
        }
        SyncedOption::ResourcePacks | SyncedOption::DataPacks => {
            synced_packs::detach(metadata, option, state).await
        }
        SyncedOption::Screenshots => Ok(()),
    }
}

async fn canonical_exists(
    option: SyncedOption,
    state: &State,
) -> crate::Result<bool> {
    Ok(match option {
        SyncedOption::GameOptions => {
            super::game_options::canonical_exists(state).await?
        }
        SyncedOption::CommandHistory => command_history_path(state).exists(),
        SyncedOption::CreativeHotbars => hotbar_state_exists(state).await?,
        SyncedOption::MultiplayerServers => {
            synced_servers::canonical_exists(state).await?
        }
        SyncedOption::Screenshots
        | SyncedOption::ResourcePacks
        | SyncedOption::DataPacks => true,
    })
}

pub(super) async fn option_effective(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<bool> {
    if sync_files_are_protected(metadata)
        || instance_is_running(metadata, state).await?
    {
        return Ok(false);
    }
    option_participates(metadata, option, state).await
}

async fn option_participates(
    metadata: &InstanceMetadata,
    option: SyncedOption,
    state: &State,
) -> crate::Result<bool> {
    if pending::contains(&metadata.instance.id, option, state).await? {
        return Ok(false);
    }
    let global = get_global_options_with_state(state).await?;
    Ok(instance_option_enabled(metadata, option)
        && capability(metadata, option, global.get(option), state)
            .await
            .supported)
}

fn is_linked_server_project(link: &InstanceLink) -> bool {
    matches!(
        link,
        InstanceLink::ServerProject { .. }
            | InstanceLink::ServerProjectModpack { .. }
            | InstanceLink::ModrinthHosting { .. }
    )
}

fn option_from_str(value: &str) -> Option<SyncedOption> {
    match value {
        "game_options" => Some(SyncedOption::GameOptions),
        "command_history" => Some(SyncedOption::CommandHistory),
        "multiplayer_servers" => Some(SyncedOption::MultiplayerServers),
        "creative_hotbars" => Some(SyncedOption::CreativeHotbars),
        "screenshots" => Some(SyncedOption::Screenshots),
        "resource_packs" => Some(SyncedOption::ResourcePacks),
        "data_packs" => Some(SyncedOption::DataPacks),
        _ => None,
    }
}
