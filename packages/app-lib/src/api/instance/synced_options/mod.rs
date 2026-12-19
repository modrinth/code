mod command_history;
mod files;
pub(super) mod game_options;
mod hotbars;
mod orchestration;
pub(in crate::api::instance) mod pending;

const COMMAND_HISTORY_FILE: &str = "command_history.txt";
const HOTBAR_FILE: &str = "hotbar.nbt";

pub use self::command_history::{get_command_history, set_command_history};
pub(super) use self::files::{
    CheckpointStatus, begin_checkpoint, checkpoint, detach_link, ensure_link,
    finish_checkpoint, finish_plain_checkpoint, instance_dir,
    instance_is_running, instance_option_enabled, nbt_from_bytes, nbt_to_bytes,
    option_can_apply_while_running, read_nbt, read_nbt_file, safe_instance_id,
    sync_files_are_protected,
};
pub(crate) use self::orchestration::capture_sources;
pub(super) use self::orchestration::instance_option_supported;
pub use self::orchestration::{
    GlobalSyncedOptions, SyncedOptionCapability, SyncedOptionJoinAction,
    SyncedOptionJoinPreview, SyncedOptionJoinResolution, SyncedOptionsOverview,
    get_capabilities, get_global_options, get_initialized_options,
    get_instance_option_join_preview, get_overview, get_synced_options_folder,
    reconcile_all, reconcile_instance, set_global_option, set_instance_option,
    synced_options_path,
};
pub(crate) use self::orchestration::{
    after_game_exit, capture_options_file, monitor_persisted_processes,
    prepare_instance_update, prepare_launch,
    reconcile_instance_after_pack_update, recover_pending_options,
    remove_generated_instance_files,
};
