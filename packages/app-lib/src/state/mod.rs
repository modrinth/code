//! Theseus state management system
use crate::ErrorKind;
use crate::util::fetch::{FetchSemaphore, IoSemaphore};
use anyhow::anyhow;
use modrinth_sandbox::SandboxEnv;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock};
use tokio::sync::watch::Sender;
use tokio::sync::{Mutex, OnceCell, Semaphore};

use crate::state::instances::watcher::FileWatcher;
use sqlx::SqlitePool;

// Submodules
mod dirs;
pub use self::dirs::*;

mod instance_types;
pub use self::instance_types::*;

pub(crate) mod instances;
pub use self::instances::*;
pub(crate) use self::instances::{StoredOption, StoredPreference};
pub(crate) use self::instances::{
    game_options_sync_is_enabled, load_game_option_preferences,
    load_game_options_sync_state, load_shared_game_options,
    shared_game_options_exist,
};

mod settings;
pub use self::settings::*;

mod onboarding_checklist;
pub use self::onboarding_checklist::*;

mod process;
pub use self::process::*;

mod java_globals;
pub use self::java_globals::*;

mod discord;
pub use self::discord::*;

mod minecraft_auth;
pub use self::minecraft_auth::*;

pub mod minecraft_skins;

mod cache;
pub use self::cache::*;

pub mod content_store;
pub(crate) mod runtime_cache;

mod friends;
pub use self::friends::*;

mod installs;
pub(crate) use self::installs::Installs;

mod instance_locks;
pub(crate) use self::instance_locks::InstanceLocks;

mod presence;
pub use self::presence::Presence;

mod synced_options;
pub(crate) use self::synced_options::SyncedOptions;

mod tunnel;
pub use self::tunnel::*;

pub(crate) mod app_analytics;

pub mod db;
pub(crate) mod db_backup;
mod mr_auth;

pub use self::mr_auth::*;

mod legacy_converter;

pub mod attached_world_data;
pub mod hidden_instances;
pub mod server_join_log;

enum StartupPhase {
    Pending,
    Ready,
    Failed(String),
}

static LAUNCHER_STATE: OnceCell<Arc<State>> = OnceCell::const_new();
static STATE_STARTUP: LazyLock<Sender<StartupPhase>> =
    LazyLock::new(|| Sender::new(StartupPhase::Pending));
static STATE_STARTUP_LOCK: Mutex<()> = Mutex::const_new(());
pub struct State {
    startup_complete: AtomicBool,
    /// Information on the location of files used in the launcher
    pub directories: DirectoryInfo,
    pub content_store: content_store::ContentStore,

    /// Semaphore used to limit concurrent network requests and avoid errors
    pub fetch_semaphore: FetchSemaphore,
    /// Semaphore used to limit concurrent I/O and avoid errors
    pub io_semaphore: IoSemaphore,
    /// Semaphore to limit concurrent API requests. This is separate from the fetch semaphore
    /// to keep API functionality while the app is performing intensive tasks.
    pub api_semaphore: FetchSemaphore,
    pub(crate) installs: Installs,
    pub(crate) instance_locks: InstanceLocks,
    pub(crate) synced_options: SyncedOptions,

    pub presence: Presence,

    /// App analytics client, `None` on platforms analytics don't support or
    /// when it failed to start.
    pub analytics: Option<modrinth_app_analytics_sdk::AppAnalytics>,

    /// Process manager
    pub process_manager: ProcessManager,

    // NOTE: we explicitly must NOT store the app identifier in the state object,
    // because creating the state object is fallible (e.g. database missing),
    // but we rely on the app identifier to create the state (data dir).
    //
    // /// App identifier string (like com.modrinth.ModrinthApp)
    // pub app_identifier: String,
    pub restart_after_pending_update: AtomicBool,

    pub(crate) pool: SqlitePool,

    pub(crate) file_watcher: FileWatcher,
    /// Created from [`SandboxEnv::new`], or the reason sandboxing is
    /// unavailable on this system.
    pub sandbox_env: Result<SandboxEnv, String>,
    /// Created from [`SandboxEnv::noop`].
    pub sandbox_env_noop: SandboxEnv,
}

impl State {
    pub async fn init(app_identifier: String) -> crate::Result<()> {
        let _startup = STATE_STARTUP_LOCK.lock().await;
        let result = LAUNCHER_STATE
            .get_or_try_init(|| async {
                STATE_STARTUP.send_replace(StartupPhase::Pending);
                Self::initialize_state(app_identifier).await
            })
            .await;
        STATE_STARTUP.send_replace(match &result {
            Ok(_) => StartupPhase::Ready,
            Err(error) => StartupPhase::Failed(format!("{error:#}")),
        });
        let state = result?;

        if state
            .startup_complete
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Ok(());
        }
        state.content_store.recover(None).await?;
        if let Err(error) =
            instances::recover_pending_instance_removals(state).await
        {
            tracing::warn!("Pending instance removals deferred: {error:#}");
        }
        crate::install::recovery::recover_interrupted_jobs(state).await?;
        content_store::migrate(state).await?;
        state
            .startup_complete
            .store(true, std::sync::atomic::Ordering::Release);
        tokio::spawn(async move {
            loop {
                if let Err(error) =
                    content_store::migrate_instance_copies(state).await
                {
                    tracing::warn!("Content copy migration deferred: {error}");
                }
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            }
        });
        tokio::spawn(async move {
            let mut interval =
                tokio::time::interval(std::time::Duration::from_secs(600));
            interval.set_missed_tick_behavior(
                tokio::time::MissedTickBehavior::Skip,
            );
            loop {
                interval.tick().await;
                if let Err(error) =
                    crate::api::instance::synced_packs::migrate_store(state)
                        .await
                {
                    tracing::warn!("Synced-pack migration deferred: {error}");
                }
                if let Err(error) =
                    CachedEntry::purge_long_expired(&state.pool).await
                {
                    tracing::warn!("Expired cache cleanup deferred: {error}");
                }
                if let Err(error) =
                    state.content_store.cleanup(state, false).await
                {
                    tracing::debug!(
                        "Shared content cache cleanup deferred: {error}"
                    );
                }
                if let Err(error) =
                    instances::recover_pending_instance_removals(state).await
                {
                    tracing::warn!(
                        "Pending instance removals deferred: {error:#}"
                    );
                }
                if let Err(error) =
                    instances::retry_generated_file_cleanup(state).await
                {
                    tracing::warn!("Instance file cleanup deferred: {error:#}");
                }
            }
        });

        tokio::task::spawn(async move {
            crate::api::instance::start_game_locale_indexer(Arc::clone(state));
            instances::watcher::watch_instances_init(
                &state.file_watcher,
                &state.directories,
                &state.pool,
            )
            .await;

            if let Err(error) =
                crate::api::instance::monitor_persisted_processes().await
            {
                tracing::error!(
                    "Failed to monitor persisted Minecraft processes: {error}"
                );
            }

            if let Err(error) =
                crate::api::instance::reconcile_all_synced_options().await
            {
                tracing::error!(
                    "Failed to reconcile instance synced options during startup: {error}"
                );
            }

            if let Err(e) = crate::api::instance::migrate_legacy_icons().await {
                tracing::error!("Error migrating legacy instance icons: {e}");
            }

            tokio::spawn(async move {
                if let Err(error) =
                    crate::launcher::refresh_installed_version_info(state).await
                {
                    tracing::error!("Failed to refresh version info: {error}");
                }
            });

            let res = tokio::try_join!(
                state.presence.discord_rpc.clear_to_default(
                    true,
                    &state.pool,
                    &state.process_manager,
                ),
                refresh_all_instances(state),
                Settings::migrate(&state.pool),
                ModrinthCredentials::refresh_all(
                    &state.pool,
                    &state.fetch_semaphore,
                ),
            );

            if let Err(e) = res {
                tracing::error!("Error running discord RPC: {e}");
            }

            let _ = state
                .presence
                .friends_socket
                .connect(
                    &state.pool,
                    &state.api_semaphore,
                    &state.process_manager,
                )
                .await;
            let _ = FriendsSocket::socket_loop(Arc::clone(state)).await;
        });

        Ok(())
    }

    /// Get the current launcher state, waiting for initialization.
    pub async fn get() -> crate::Result<Arc<Self>> {
        if let Some(state) = LAUNCHER_STATE.get() {
            return Ok(Arc::clone(state));
        }

        let mut phases = STATE_STARTUP.subscribe();
        let phase = phases
            .wait_for(|phase| !matches!(phase, StartupPhase::Pending))
            .await
            .expect("the startup sender is static and never dropped");
        match &*phase {
            StartupPhase::Ready => Ok(Arc::clone(
                LAUNCHER_STATE
                    .get()
                    .expect("state is set before startup is marked ready"),
            )),
            StartupPhase::Failed(message) => Err(anyhow!("{message}")),
            StartupPhase::Pending => {
                unreachable!(
                    "wait_for returns only once the phase has left Pending"
                )
            }
        }
    }

    pub fn initialized() -> bool {
        LAUNCHER_STATE.initialized()
    }

    pub fn get_if_initialized() -> Option<Arc<Self>> {
        LAUNCHER_STATE.get().map(Arc::clone)
    }

    #[tracing::instrument]
    async fn initialize_state(
        app_identifier: String,
    ) -> crate::Result<Arc<Self>> {
        tracing::info!("Connecting to app database");
        let settings_dir = DirectoryInfo::initial_settings_dir_path(
            &app_identifier,
        )
        .ok_or(ErrorKind::FSError(
            "could not find the application directory".to_string(),
        ))?;
        let store_lock =
            content_store::ContentStore::lock_process(&settings_dir).await?;
        let pool = db::connect(&app_identifier).await?;

        legacy_converter::migrate_legacy_data(&pool).await?;

        tracing::info!("Fetching app settings");
        let mut settings = Settings::get(&pool).await?;

        let fetch_semaphore =
            FetchSemaphore(Semaphore::new(settings.max_concurrent_downloads));
        let io_semaphore =
            IoSemaphore(Semaphore::new(settings.max_concurrent_writes));
        let api_semaphore =
            FetchSemaphore(Semaphore::new(settings.max_concurrent_downloads));

        tracing::info!("Initializing directories");
        DirectoryInfo::move_launcher_directory(
            &mut settings,
            &pool,
            &io_semaphore,
            &app_identifier,
        )
        .await?;

        let directories =
            DirectoryInfo::init(settings.custom_dir, &app_identifier).await?;
        let content_store = content_store::ContentStore::new(
            &directories,
            pool.clone(),
            store_lock,
        )
        .await?;

        let presence = Presence::init()?;

        let analytics = app_analytics::init(&pool, settings.telemetry).await;

        tracing::info!("Initializing file watcher");
        let file_watcher = instances::watcher::init_watcher().await?;

        let process_manager = ProcessManager::new();

        let sandbox_env = SandboxEnv::new().await.map_err(|error| {
            tracing::error!("Failed to set up sandboxing: {error:?}");
            format!("{error:#}")
        });
        let sandbox_env_noop = SandboxEnv::noop();

        Ok(Arc::new(Self {
            startup_complete: AtomicBool::new(false),
            directories,
            content_store,
            fetch_semaphore,
            io_semaphore,
            api_semaphore,
            installs: Installs::new(),
            instance_locks: InstanceLocks::default(),
            synced_options: SyncedOptions::default(),
            presence,
            analytics,
            process_manager,
            restart_after_pending_update: AtomicBool::new(false),
            pool,
            file_watcher,
            sandbox_env,
            sandbox_env_noop,
        }))
    }
}
