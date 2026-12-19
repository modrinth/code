use crate::install::control::CURRENT_INSTALL;
use crate::state::{
    InstanceInstallStage, LauncherFeatureVersion, ReleaseChannel,
};
use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use modrinth_content_management::icons::{IconBackground, IconConfig};

#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize,
)]
pub struct InstanceSyncedOptions {
    #[serde(default)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncedOption {
    GameOptions,
    CommandHistory,
    MultiplayerServers,
    CreativeHotbars,
    Screenshots,
    ResourcePacks,
    DataPacks,
}

impl SyncedOption {
    pub const fn is_available(self) -> bool {
        !matches!(self, Self::DataPacks)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GameOptions => "game_options",
            Self::CommandHistory => "command_history",
            Self::MultiplayerServers => "multiplayer_servers",
            Self::CreativeHotbars => "creative_hotbars",
            Self::Screenshots => "screenshots",
            Self::ResourcePacks => "resource_packs",
            Self::DataPacks => "data_packs",
        }
    }

    pub const ALL: [Self; 7] = [
        Self::GameOptions,
        Self::CommandHistory,
        Self::MultiplayerServers,
        Self::CreativeHotbars,
        Self::Screenshots,
        Self::ResourcePacks,
        Self::DataPacks,
    ];
}

pub type InstanceSyncedOption = SyncedOption;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub path: String,
    pub applied_content_set_id: Option<String>,
    pub install_stage: InstanceInstallStage,
    pub launcher_feature_version: LauncherFeatureVersion,
    pub update_channel: ReleaseChannel,
    pub name: String,
    pub icon_path: Option<String>,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
    pub last_played: Option<DateTime<Utc>>,
    pub submitted_time_played: u64,
    pub recent_time_played: u64,
}

impl Instance {
    pub(crate) fn ensure_content_unlocked(&self) -> crate::Result<()> {
        if matches!(
            self.install_stage,
            InstanceInstallStage::MinecraftInstalling
                | InstanceInstallStage::PackInstalling
        ) && !CURRENT_INSTALL
            .try_with(|control| control.targets(&self.id))
            .unwrap_or(false)
        {
            anyhow::bail!(crate::ErrorKind::InputError(
                "content cannot be changed while this instance is installing or updating".to_string(),
            ));
        }
        Ok(())
    }
}

pub(crate) fn playtime_to_storage(
    value: u64,
    column: &str,
) -> crate::Result<i64> {
    i64::try_from(value).context(crate::ErrorKind::InputError(format!(
        "expected {column} to fit in SQLite INTEGER"
    )))
}
