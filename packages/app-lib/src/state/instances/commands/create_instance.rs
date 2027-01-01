use crate::install::control::CURRENT_INSTALL;
use crate::launcher::get_loader_version_from_profile;
use crate::state::instances::{
    ContentSet, ContentSetStatus, ContentSourceKind, Instance,
    InstanceLaunchOverrides, InstanceLink,
    adapters::sqlite::{content_rows, instance_rows},
};
use crate::state::{
    IconConfig, InstanceInstallStage, LauncherFeatureVersion, ModLoader,
    ReleaseChannel, State,
};
use crate::util::fetch;
use crate::util::io;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::{info, trace};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateInstance {
    pub name: String,
    pub path: Option<String>,
    pub game_version: String,
    pub loader: ModLoader,
    pub loader_version: Option<String>,
    pub icon_path: Option<String>,
    pub icon_config: Option<IconConfig>,
    pub link: InstanceLink,
}

pub(crate) async fn create_instance(
    input: CreateInstance,
    state: &State,
) -> crate::Result<Instance> {
    trace!("Creating new instance. {}", input.name);

    let (path, full_path) =
        resolve_instance_path(&input.name, input.path.as_deref(), state)
            .await?;

    let result = async {
        info!(
            "Creating instance at path {}",
            &io::canonicalize(&full_path)?.display()
        );

        let loader_version = if input.loader != ModLoader::Vanilla {
            get_loader_version_from_profile(
                &input.game_version,
                input.loader,
                input.loader_version.as_deref(),
                &state.directories,
            )
            .await?
            .map(|value| value.id)
        } else {
            None
        };

        let icon_path =
            resolve_icon_path(input.icon_path.as_deref(), true, state).await?;
        let now = Utc::now();
        let instance_id = format!("local:{}", Uuid::new_v4());
        let content_set_id = format!("content-set:{}", Uuid::new_v4());
        let install = CURRENT_INSTALL.try_with(Clone::clone).ok();
        let instance = Instance {
            id: instance_id.clone(),
            path: path.clone(),
            applied_content_set_id: Some(content_set_id.clone()),
            install_stage: if install.is_some() {
                InstanceInstallStage::MinecraftInstalling
            } else {
                InstanceInstallStage::NotInstalled
            },
            launcher_feature_version: LauncherFeatureVersion::MOST_RECENT,
            update_channel: ReleaseChannel::Release,
            name: input.name,
            icon_path,
            created: now,
            modified: now,
            last_played: None,
            submitted_time_played: 0,
            recent_time_played: 0,
        };
        let content_set = ContentSet {
            id: content_set_id,
            instance_id: instance_id.clone(),
            name: "Default".to_string(),
            source_kind: content_source_kind(&input.link),
            status: ContentSetStatus::Available,
            game_version: input.game_version,
            protocol_version: None,
            loader: input.loader,
            loader_version,
            created: now,
            modified: now,
        };
        let launch_overrides =
            InstanceLaunchOverrides::empty(instance_id.clone());

        let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
        instance_rows::insert_instance(&instance, &mut tx).await?;
        instance_rows::insert_default_instance_sync_preferences(
            &instance_id,
            &mut tx,
        )
        .await?;
        if let Some(icon_config) = &input.icon_config {
            instance_rows::update_instance_icon_config(
                &instance_id,
                Some(icon_config),
                &mut tx,
            )
            .await?;
        }
        content_rows::insert_content_set(&content_set, &mut tx).await?;
        instance_rows::upsert_instance_link(&instance_id, &input.link, &mut tx)
            .await?;
        instance_rows::replace_instance_groups(&instance_id, &[], &mut tx)
            .await?;
        instance_rows::upsert_instance_launch_overrides(
            &launch_overrides,
            &mut tx,
        )
        .await?;
        if let Some(control) = &install {
            crate::install::store::attach_created_instance(
                control,
                &instance_id,
                &mut tx,
            )
            .await?;
        }
        tx.commit().await?;

        crate::state::instances::watcher::watch_instance_folder(
            &instance.id,
            &instance.path,
            &state.file_watcher,
            &state.directories,
        )
        .await;
        if install.is_none()
            && let Err(error) =
                crate::api::instance::reconcile_instance_synced_options(
                    &instance.id,
                )
                .await
        {
            tracing::warn!(
                "Failed to reconcile synced options for newly created instance {}: {error}",
                instance.id
            );
        }

        Ok(instance)
    }
    .await;

    if result.is_err() {
        let _ = io::remove_dir_all(&full_path).await;
    }

    result
}

async fn resolve_instance_path(
    name: &str,
    path: Option<&str>,
    state: &State,
) -> crate::Result<(String, std::path::PathBuf)> {
    let base_path = path
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| sanitize_instance_name(name));
    crate::state::content_store::validate_relative(&base_path)?;
    let root = state.directories.instances_dir();
    io::create_dir_all(&root).await?;
    let mut path = base_path.clone();
    let mut suffix = 1;
    loop {
        if instance_rows::get_instance_by_path(&path, &state.pool)
            .await?
            .is_none()
        {
            let full_path = root.join(&path);
            match io::create_dir(&full_path).await {
                Ok(()) => return Ok((path, full_path)),
                Err(error)
                    if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        path = format!("{base_path} ({suffix})");
        suffix += 1;
    }
}

pub(crate) async fn resolve_icon_path(
    icon_path: Option<&str>,
    ignore_remote_icon_errors: bool,
    state: &State,
) -> crate::Result<Option<String>> {
    let Some(icon) = icon_path else {
        return Ok(None);
    };

    let file = if icon.starts_with("https://") || icon.starts_with("http://") {
        let cached = async {
            let bytes = fetch::fetch(
                icon,
                None,
                None,
                None,
                &state.fetch_semaphore,
                &state.pool,
            )
            .await?;
            crate::api::instance::cache_icon(bytes, state).await
        }
        .await;
        match cached {
            Ok(file) => file,
            Err(error) if ignore_remote_icon_errors => {
                tracing::warn!(
                    icon,
                    "Error while getting instance icon: {error}"
                );
                return Ok(None);
            }
            Err(error) => return Err(error),
        }
    } else {
        crate::api::instance::cache_icon_from_path(
            &state.directories.caches_dir().join(icon),
            state,
        )
        .await?
    };

    Ok(Some(file.to_string_lossy().to_string()))
}

fn content_source_kind(link: &InstanceLink) -> ContentSourceKind {
    match link {
        InstanceLink::Unmanaged => ContentSourceKind::Local,
        InstanceLink::ModrinthModpack { .. } => {
            ContentSourceKind::ModrinthModpack
        }
        InstanceLink::ServerProject { .. }
        | InstanceLink::ServerProjectModpack { .. } => {
            ContentSourceKind::ServerProject
        }
        InstanceLink::ModrinthHosting { .. } => {
            ContentSourceKind::ModrinthHosting
        }
        InstanceLink::ImportedModpack { .. } => {
            ContentSourceKind::ImportedModpack
        }
        InstanceLink::SharedInstance { .. } => {
            ContentSourceKind::SharedInstance
        }
    }
}

fn sanitize_instance_name(input: &str) -> String {
    input
        .replace(
            ['/', '\\', '?', '*', ':', '\'', '\"', '|', '<', '>', '!'],
            "_",
        )
        .trim_end_matches(['.', ' '])
        .to_string()
}
