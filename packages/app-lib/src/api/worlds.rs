use crate::data::ModLoader;
use crate::instance::get_full_path;
use crate::launcher::get_loader_version_from_profile;
use crate::server_address::{parse_server_address, resolve_server_address};
use crate::state::attached_world_data::AttachedWorldData;
use crate::state::{
    InstanceInstallStage, attached_world_data, server_join_log,
};
use crate::util::protocol_version::OLD_PROTOCOL_VERSIONS;
pub use crate::util::protocol_version::ProtocolVersion;
pub use crate::util::server_ping::{
    ServerGameProfile, ServerPlayers, ServerStatus, ServerVersion,
};
use crate::util::{io, server_ping};
use crate::{ErrorKind, Result, State, launcher};
use anyhow::{Context, ensure};
use async_minecraft_ping::ServerDescription;

use chrono::{DateTime, Local, TimeZone, Utc};
use either::Either;
use enumset::{EnumSet, EnumSetType};
use fs4::tokio::AsyncFileExt;
use futures::{StreamExt, stream};

use quartz_nbt::{NbtCompound, NbtTag};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::io::{Error as IoError, ErrorKind as IoErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;
use tokio::fs::File as AsyncFile;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;
use url::Url;

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct WorldWithInstance {
    pub instance_id: String,
    #[serde(flatten)]
    pub world: World,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct World {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played: Option<DateTime<Utc>>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "either::serde_untagged_optional"
    )]
    pub icon: Option<Either<PathBuf, Url>>,
    pub display_status: DisplayStatus,
    #[serde(flatten)]
    pub details: WorldDetails,
}

impl World {
    pub fn world_type(&self) -> WorldType {
        match self.details {
            WorldDetails::Singleplayer { .. } => WorldType::Singleplayer,
            WorldDetails::Server { .. } => WorldType::Server,
        }
    }

    pub fn world_id(&self) -> &str {
        match &self.details {
            WorldDetails::Singleplayer { path, .. } => path,
            WorldDetails::Server { address, .. } => address,
        }
    }
}

#[derive(
    Serialize, Deserialize, Debug, Copy, Clone, PartialEq, Eq, Hash, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum WorldType {
    #[default]
    Singleplayer,
    Server,
}

impl WorldType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Singleplayer => "singleplayer",
            Self::Server => "server",
        }
    }

    pub fn from_string(string: &str) -> Self {
        match string {
            "singleplayer" => Self::Singleplayer,
            "server" => Self::Server,
            _ => Self::Singleplayer,
        }
    }
}

#[derive(Deserialize, Serialize, EnumSetType, Debug, Default)]
#[serde(rename_all = "snake_case")]
#[enumset(serialize_repr = "list")]
pub enum DisplayStatus {
    #[default]
    Normal,
    Hidden,
    Favorite,
}

impl DisplayStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Hidden => "hidden",
            Self::Favorite => "favorite",
        }
    }

    pub fn from_string(string: &str) -> Self {
        match string {
            "normal" => Self::Normal,
            "hidden" => Self::Hidden,
            "favorite" => Self::Favorite,
            _ => Self::Normal,
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorldDetails {
    Singleplayer {
        path: String,
        game_mode: SingleplayerGameMode,
        hardcore: bool,
        locked: bool,
    },
    Server {
        index: usize,
        server_id: String,
        source: crate::api::instance::ServerSource,
        address: String,
        pack_status: ServerPackStatus,
        #[serde(skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content_kind: Option<String>,
    },
}

#[derive(Deserialize, Serialize, Debug, Copy, Clone, Default)]
#[serde(rename_all = "snake_case")]
pub enum SingleplayerGameMode {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

#[derive(Deserialize, Serialize, Debug, Copy, Clone, Default)]
#[serde(rename_all = "snake_case")]
pub enum ServerPackStatus {
    Enabled,
    Disabled,
    #[default]
    Prompt,
}

impl From<Option<bool>> for ServerPackStatus {
    fn from(value: Option<bool>) -> Self {
        match value {
            Some(true) => ServerPackStatus::Enabled,
            Some(false) => ServerPackStatus::Disabled,
            None => ServerPackStatus::Prompt,
        }
    }
}

impl From<ServerPackStatus> for Option<bool> {
    fn from(val: ServerPackStatus) -> Self {
        match val {
            ServerPackStatus::Enabled => Some(true),
            ServerPackStatus::Disabled => Some(false),
            ServerPackStatus::Prompt => None,
        }
    }
}

pub async fn get_recent_worlds(
    limit: usize,
    display_statuses: EnumSet<DisplayStatus>,
) -> Result<Vec<WorldWithInstance>> {
    let state = State::get().await?;
    {
        let _guard = state.synced_options.lock().await;
        crate::instance::synced_servers::capture_server_changes(&state).await?;
    }
    let instances_dir = state.directories.instances_dir();

    let mut instances = crate::state::list_instances(&state.pool).await?;
    instances.sort_by_key(|x| Reverse(x.instance.last_played));

    let mut result = Vec::with_capacity(limit);

    let mut least_recent_time = None;
    for instance in instances {
        if result.len() >= limit
            && instance.instance.last_played < least_recent_time
        {
            break;
        }
        let instance_id = &instance.instance.id;
        let instance_path = &instance.instance.path;
        let instance_dir = instances_dir.join(instance_path);
        let instance_worlds =
            get_all_worlds_in_instance(instance_id, &instance_dir).await;
        if let Err(e) = instance_worlds {
            tracing::error!(
                "Failed to get worlds for instance {}: {}",
                instance_id,
                e
            );
            continue;
        }
        for world in instance_worlds? {
            let is_older = least_recent_time.is_none()
                || world.last_played < least_recent_time;
            if result.len() >= limit && is_older {
                continue;
            }
            if !display_statuses.contains(world.display_status) {
                continue;
            }
            if is_older {
                least_recent_time = world.last_played;
            }
            result.push(WorldWithInstance {
                instance_id: instance_id.clone(),
                world,
            });
        }
        if result.len() > limit {
            result.sort_by_key(|x| Reverse(x.world.last_played));
            result.truncate(limit);
        }
    }

    if result.len() <= limit {
        result.sort_by_key(|x| Reverse(x.world.last_played));
    }
    Ok(result)
}

pub async fn get_instance_worlds(instance_id: &str) -> Result<Vec<World>> {
    let state = State::get().await?;
    if let Some(metadata) =
        crate::state::get_instance(instance_id, &state.pool).await?
        && metadata.synced_options.multiplayer_servers
    {
        let _guard = state.synced_options.lock().await;
        crate::instance::synced_servers::capture_server_changes(&state).await?;
        crate::instance::synced_servers::reconcile_servers(&metadata, &state)
            .await?;
    }
    get_all_worlds_in_instance(instance_id, &get_full_path(instance_id).await?)
        .await
}

async fn resolve_instance_id(instance: &str, state: &State) -> Result<String> {
    resolve_instance_identity(instance, state)
        .await
        .map(|(instance_id, _)| instance_id)
}

async fn resolve_instance_identity(
    instance: &str,
    state: &State,
) -> Result<(String, String)> {
    let row = sqlx::query!(
        "
		SELECT id, path
		FROM instances
		WHERE id = ? OR path = ?
		ORDER BY CASE WHEN id = ? THEN 0 ELSE 1 END
		LIMIT 1
		",
        instance,
        instance,
        instance,
    )
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ErrorKind::InputError(format!(
        "unknown instance id or path {instance}"
    )))?;

    Ok((row.id, row.path))
}

#[tracing::instrument(name = "worlds_instance", skip_all, fields(instance_id))]
async fn get_all_worlds_in_instance(
    instance_id: &str,
    instance_dir: &Path,
) -> Result<Vec<World>> {
    let state = State::get().await?;
    state
        .scans
        .worlds
        .run(instance_id, "worlds", || {
            read_worlds(instance_id, instance_dir, &state)
        })
        .await
}

async fn read_worlds(
    instance_id: &str,
    instance_dir: &Path,
    state: &State,
) -> Result<Vec<World>> {
    let mut worlds = vec![];
    let present =
        get_singleplayer_worlds_in_instance(instance_dir, &mut worlds).await?;
    get_server_worlds_in_instance(instance_id, instance_dir, &mut worlds)
        .await?;

    let attached_data =
        AttachedWorldData::get_all_for_instance(instance_id, &state.pool)
            .await?;
    if !attached_data.is_empty() {
        if let Some(present) = present
            && !crate::state::instance_has_running_process(instance_id, state)
                .await?
            && let Some(metadata) =
                crate::state::get_instance(instance_id, &state.pool).await?
            && metadata.instance.install_stage
                == InstanceInstallStage::Installed
        {
            for (kind, id) in attached_data.keys() {
                if *kind == WorldType::Singleplayer
                    && !present.contains(id)
                    && world_was_deleted(instance_dir, id).await
                {
                    AttachedWorldData::remove_for_world(
                        instance_id,
                        *kind,
                        id,
                        &state.pool,
                    )
                    .await?;
                }
            }
        }
        for world in &mut worlds {
            if let Some(data) = attached_data
                .get(&(world.world_type(), world.world_id().to_owned()))
            {
                attach_world_data_to_world(world, data);
            }
        }
    }

    Ok(worlds)
}

async fn singleplayer_world_paths(
    saves_dir: PathBuf,
) -> Result<(Vec<PathBuf>, Option<HashSet<String>>)> {
    io::read_batch(move |fs| -> Result<_> {
        let Some(entries) = io::optional(fs.read_dir(&saves_dir))? else {
            return Ok((Vec::new(), None));
        };
        let mut present = HashSet::new();
        let mut paths = Vec::new();
        let mut complete = true;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    complete = false;
                    tracing::warn!(%error, "Skipping unreadable save entry");
                    continue;
                }
            };
            present.insert(entry.file_name().to_string_lossy().into_owned());
            if entry.file_type()?.is_file() {
                continue;
            }
            let path = entry.path();
            match fs.exists(&path.join("level.dat")) {
                Ok(true) => paths.push(path),
                Ok(false) => {}
                Err(error) => {
                    complete = false;
                    tracing::warn!(%error, "Could not check world metadata");
                }
            }
        }
        Ok((paths, complete.then_some(present)))
    })
    .await
}

async fn world_was_deleted(instance_dir: &Path, id: &str) -> bool {
    let saves = instance_dir.join("saves");
    matches!(
        io::symlink_metadata_if_exists(&saves.join(id)).await,
        Ok(None)
    ) && io::metadata(saves).await.is_ok_and(|dir| dir.is_dir())
}

async fn get_singleplayer_worlds_in_instance(
    instance_dir: &Path,
    worlds: &mut Vec<World>,
) -> Result<Option<HashSet<String>>> {
    const WORLD_READ_CONCURRENCY: usize = 8;
    let (paths, mut present) =
        singleplayer_world_paths(instance_dir.join("saves")).await?;
    let mut reads = stream::iter(paths)
        .map(read_singleplayer_world)
        .buffer_unordered(WORLD_READ_CONCURRENCY);
    while let Some(result) = reads.next().await {
        match result {
            Ok(world) => worlds.push(world),
            Err(error) => {
                present = None;
                tracing::warn!("Skipping unreadable world: {error}");
            }
        }
    }

    Ok(present)
}

pub async fn get_singleplayer_world(
    instance: &str,
    world: &str,
) -> Result<World> {
    let state = State::get().await?;
    let (instance_id, instance_path) =
        resolve_instance_identity(instance, &state).await?;
    let instance_dir = state.directories.instances_dir().join(instance_path);
    let mut world =
        read_singleplayer_world(get_world_dir(&instance_dir, world)).await?;

    if let Some(data) = AttachedWorldData::get_for_world(
        &instance_id,
        world.world_type(),
        world.world_id(),
        &state.pool,
    )
    .await?
    {
        attach_world_data_to_world(&mut world, &data);
    }
    Ok(world)
}

#[tracing::instrument(
	name = "singleplayer_world",
	skip_all,
	fields(world = %world_path.file_name().unwrap_or_default().to_string_lossy())
)]
async fn read_singleplayer_world(world_path: PathBuf) -> Result<World> {
    if let Some(_lock) = try_get_world_session_lock(&world_path).await? {
        read_singleplayer_world_maybe_locked(world_path, false).await
    } else {
        read_singleplayer_world_maybe_locked(world_path, true).await
    }
}

async fn read_level_data(path: PathBuf) -> Result<NbtCompound> {
    io::read_batch(move |fs| {
        let mut file = fs.open(&path)?;
        let (root, _) = quartz_nbt::io::read_nbt(
            &mut file,
            quartz_nbt::io::Flavor::GzCompressed,
        )?;
        Ok(root)
    })
    .await
}

async fn read_singleplayer_world_maybe_locked(
    world_path: PathBuf,
    locked: bool,
) -> Result<World> {
    let root = read_level_data(world_path.join("level.dat")).await?;
    let data =
        root.get::<_, &NbtCompound>("Data")
            .context(ErrorKind::InputError(
                "missing Data tag in level.dat".into(),
            ))?;

    let level_name = data
        .get::<_, &str>("LevelName")
        .unwrap_or_default()
        .to_string();

    let last_played = data.get::<_, i64>("LastPlayed").unwrap_or(0);
    let game_type = data.get::<_, i32>("GameType").unwrap_or(0);
    let hardcore = read_hardcore(data);

    let icon = if io::exists(world_path.join("icon.png"))
        .await
        .unwrap_or(false)
    {
        Some(Either::Left(world_path.join("icon.png")))
    } else {
        None
    };

    let game_mode = match game_type {
        0 => SingleplayerGameMode::Survival,
        1 => SingleplayerGameMode::Creative,
        2 => SingleplayerGameMode::Adventure,
        3 => SingleplayerGameMode::Spectator,
        _ => SingleplayerGameMode::Survival,
    };

    Ok(World {
        name: level_name,
        last_played: Utc.timestamp_millis_opt(last_played).single(),
        icon,
        display_status: DisplayStatus::Normal,
        details: WorldDetails::Singleplayer {
            path: world_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            game_mode,
            hardcore,
            locked,
        },
    })
}

fn read_hardcore(data: &NbtCompound) -> bool {
    data.get::<_, &NbtCompound>("difficulty_settings")
        .and_then(|settings| settings.get::<_, i8>("hardcore"))
        .or_else(|_| data.get::<_, i8>("hardcore"))
        .unwrap_or(0)
        != 0
}

async fn get_server_worlds_in_instance(
    instance_id: &str,
    _instance_dir: &Path,
    worlds: &mut Vec<World>,
) -> Result<()> {
    let state = State::get().await?;
    let metadata = crate::state::get_instance(instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let servers = crate::api::instance::synced_servers::list_server_records(
        &metadata, &state,
    )
    .await?;
    if servers.is_empty() {
        return Ok(());
    }

    let join_log = server_join_log::get_joins(instance_id, &state.pool)
        .await
        .ok();

    for (index, server) in servers.into_iter().enumerate() {
        if server.hidden() {
            // TODO: Figure out whether we want to hide or show direct connect servers
            continue;
        }
        let address = server.address();
        let server_id = server.id.clone();
        let world = World {
            name: server.name(),
            last_played: join_log
                .as_ref()
                .and_then(|log| {
                    let (host, port) = parse_server_address(&address).ok()?;
                    log.get(&(host.to_owned(), port))
                })
                .copied(),
            icon: server
                .icon()
                .and_then(|icon| {
                    Url::parse(&format!("data:image/png;base64,{icon}")).ok()
                })
                .map(Either::Right),
            display_status: DisplayStatus::Normal,
            details: WorldDetails::Server {
                index,
                server_id,
                source: server.source,
                address,
                pack_status: server.accept_textures().into(),
                project_id: None,
                content_kind: None,
            },
        };
        worlds.push(world);
    }
    Ok(())
}

fn attach_world_data_to_world(world: &mut World, data: &AttachedWorldData) {
    world.display_status = data.display_status;
    if let WorldDetails::Server {
        project_id,
        content_kind,
        ..
    } = &mut world.details
    {
        *project_id = data.project_id.clone();
        *content_kind = data.content_kind.clone();
    }
}

pub async fn set_world_display_status(
    instance: &str,
    world_type: WorldType,
    world_id: &str,
    display_status: DisplayStatus,
) -> Result<()> {
    let state = State::get().await?;
    let instance_id = resolve_instance_id(instance, &state).await?;
    attached_world_data::set_display_status(
        &instance_id,
        world_type,
        world_id,
        display_status,
        &state.pool,
    )
    .await?;
    Ok(())
}

pub async fn rename_world(
    instance: &Path,
    world: &str,
    new_name: &str,
) -> Result<()> {
    let world = get_world_dir(instance, world);
    let level_dat_path = world.join("level.dat");
    if !level_dat_path.exists() {
        return Ok(());
    }
    let _lock = get_world_session_lock(&world).await?;

    let mut root_data = read_level_data(level_dat_path.clone()).await?;
    let data = root_data.get_mut::<_, &mut NbtCompound>("Data")?;

    data.insert(
        "LevelName",
        NbtTag::String(new_name.trim_ascii().to_string()),
    );

    let mut level_data = vec![];
    quartz_nbt::io::write_nbt(
        &mut level_data,
        None,
        &root_data,
        quartz_nbt::io::Flavor::GzCompressed,
    )?;
    io::write(level_dat_path, level_data).await?;
    Ok(())
}

pub async fn reset_world_icon(instance: &Path, world: &str) -> Result<()> {
    let world = get_world_dir(instance, world);
    let icon = world.join("icon.png");
    if let Some(_lock) = try_get_world_session_lock(&world).await? {
        let _ = io::remove_file(icon).await;
    }
    Ok(())
}

pub async fn backup_world(instance: &Path, world: &str) -> Result<u64> {
    let world_dir = get_world_dir(instance, world);
    let lock = get_world_session_lock(&world_dir).await?;

    let backups_dir = instance.join("backups");
    let world = world.to_owned();
    let cancel = CancellationToken::new();
    let _cancel_guard = cancel.clone().drop_guard();

    let backup = io::write_batch(move |fs| -> Result<_> {
        fs.create_dir_all(&backups_dir)?;

        let name_base = {
            let now = Local::now();
            let formatted_time = now.format("%Y-%m-%d_%H-%M-%S");

            format!("{formatted_time}_{world}")
        };

        let output_path = backups_dir.join(find_available_name(
            &backups_dir,
            &name_base,
            ".zip",
        ));

        let mut temporary = fs.temporary_file_in(&backups_dir)?;
        let mut writer = zip::ZipWriter::new(temporary.as_file_mut());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);

        let mut directories = vec![world_dir.clone()];
        let mut buffer = vec![0; 256 * 1024];

        while let Some(directory) = directories.pop() {
            for entry in fs.read_dir(&directory)? {
                ensure!(!cancel.is_cancelled(), "world backup cancelled");

                let entry = entry?;
                let file_type = entry.file_type()?;

                if file_type.is_dir() {
                    directories.push(entry.path());

                    continue;
                }

                if !file_type.is_file() || entry.file_name() == "session.lock" {
                    continue;
                }

                let path = entry.path();
                let zip_filename = format!(
                    "{world}/{}",
                    path.strip_prefix(&world_dir)?
                        .display()
                        .to_string()
                        .replace('\\', "/")
                );

                writer.start_file(zip_filename, options)?;

                let mut source = fs.open(&path)?;

                loop {
                    ensure!(!cancel.is_cancelled(), "world backup cancelled");

                    let count = Read::read(&mut source, &mut buffer)?;

                    if count == 0 {
                        break;
                    }

                    Write::write_all(&mut writer, &buffer[..count])?;
                }
            }
        }

        writer.finish()?;

        let size = temporary.as_file().metadata()?.len();

        ensure!(!cancel.is_cancelled(), "world backup cancelled");

        Ok((temporary.into_temp_path(), output_path, size, lock))
    })
    .await?;
    let (temporary, output_path, size, _lock) = backup;
    io::persist(temporary, &output_path, true).await?;
    Ok(size)
}

fn find_available_name(dir: &Path, file_name: &str, extension: &str) -> String {
    static RESERVED_WINDOWS_FILENAMES: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(r#"^.*\.|(?:COM|CLOCK\$|CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\..*)?$"#)
            .case_insensitive(true)
            .build()
            .unwrap()
    });
    static COPY_COUNTER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        RegexBuilder::new(r#"^(?<name>.*) \((?<count>\d*)\)$"#)
            .case_insensitive(true)
            .unicode(true)
            .build()
            .unwrap()
    });

    let mut file_name = file_name.replace(
        [
            '/', '\n', '\r', '\t', '\0', '\x0c', '`', '?', '*', '\\', '<', '>',
            '|', '"', ':', '.', '/', '"',
        ],
        "_",
    );
    if RESERVED_WINDOWS_FILENAMES.is_match(&file_name) {
        file_name.insert(0, '_');
        file_name.push('_');
    }

    let mut count = 0;
    if let Some(find) = COPY_COUNTER_PATTERN.captures(&file_name) {
        count = find
            .name("count")
            .unwrap()
            .as_str()
            .parse::<i32>()
            .unwrap_or(0);
        let end = find.name("name").unwrap().end();
        drop(find);
        file_name.truncate(end);
    }

    if file_name.len() > 255 - extension.len() {
        file_name.truncate(255 - extension.len());
    }

    let mut current_attempt = file_name.clone();
    loop {
        if count != 0 {
            let with_count = format!(" ({count})");
            if file_name.len() > 255 - with_count.len() {
                current_attempt.truncate(255 - with_count.len());
            }
            current_attempt.push_str(&with_count);
        }

        current_attempt.push_str(extension);

        let result = dir.join(&current_attempt);
        if !result.exists() {
            return current_attempt;
        }

        count += 1;
        current_attempt.replace_range(..current_attempt.len(), &file_name);
    }
}

pub async fn delete_world(instance: &Path, world: &str) -> Result<()> {
    let world = get_world_dir(instance, world);
    let lock = get_world_session_lock(&world).await?;
    let lock_path = world.join("session.lock");

    let mut dir = io::read_dir(&world).await?;
    while let Some(entry) = dir.next_entry().await? {
        let path = entry.path();
        if entry.file_type().await?.is_dir() {
            io::remove_dir_all(path).await?;
            continue;
        }
        if path != lock_path {
            io::remove_file(path).await?;
        }
    }

    io::commit(|fs| {
        drop(lock);
        fs.remove_file(&lock_path)?;
        fs.remove_dir(&world)
    })
    .await?;

    Ok(())
}

fn get_world_dir(instance: &Path, world: &str) -> PathBuf {
    instance.join("saves").join(world)
}

async fn get_world_session_lock(world: &Path) -> Result<AsyncFile> {
    let lock_path = world.join("session.lock");
    let mut file = AsyncFile::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .await?;
    file.write_all("☃".as_bytes()).await?;
    file.sync_all().await?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs4::TryLockError::WouldBlock) => {
            Err(IoError::from(IoErrorKind::ResourceBusy)).with_context(|| {
                format!(
                    "{} is already locked by Minecraft",
                    lock_path.display()
                )
            })
        }
        Err(fs4::TryLockError::Error(error)) => Err(error.into()),
    }
}

async fn try_get_world_session_lock(world: &Path) -> Result<Option<AsyncFile>> {
    let file = AsyncFile::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(world.join("session.lock"))
        .await?;
    file.sync_all().await?;

    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs4::TryLockError::WouldBlock) => Ok(None),
        Err(fs4::TryLockError::Error(error)) => Err(error.into()),
    }
}

pub async fn add_server_to_instance(
    instance_id: &str,
    name: String,
    address: String,
    pack_status: ServerPackStatus,
    project_id: Option<String>,
    content_kind: Option<String>,
) -> Result<usize> {
    let state = State::get().await?;
    let (instance_id, _) =
        resolve_instance_identity(instance_id, &state).await?;
    let metadata = crate::state::get_instance(&instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let data = crate::api::instance::synced_servers::server_data(
        name,
        address.clone(),
        pack_status.into(),
    );
    let server_id = crate::api::instance::synced_servers::add_user_server(
        &metadata, data, &state,
    )
    .await?;
    let insert_index =
        crate::api::instance::synced_servers::list_server_records(
            &metadata, &state,
        )
        .await?
        .iter()
        .position(|server| server.id == server_id)
        .unwrap_or(0);

    if project_id.is_some() || content_kind.is_some() {
        if let Some(project_id) = &project_id {
            attached_world_data::set_project_id(
                &instance_id,
                WorldType::Server,
                &address,
                project_id,
                &state.pool,
            )
            .await?;
        }
        if let Some(content_kind) = &content_kind {
            attached_world_data::set_content_kind(
                &instance_id,
                WorldType::Server,
                &address,
                content_kind,
                &state.pool,
            )
            .await?;
        }
    }

    Ok(insert_index)
}

pub async fn ensure_managed_server_in_instance(
    instance_id: &str,
    name: String,
    address: String,
) -> Result<()> {
    let state = State::get().await?;
    let (instance_id, _) =
        resolve_instance_identity(instance_id, &state).await?;
    let metadata = crate::state::get_instance(&instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let data =
        crate::api::instance::synced_servers::server_data(name, address, None);
    crate::api::instance::synced_servers::ensure_managed_server(
        &metadata, data, &state,
    )
    .await
}

#[derive(Deserialize)]
pub struct ServerTarget {
    pub(crate) index: usize,
    pub(crate) server_id: Option<String>,
    pub(crate) name: String,
    pub(crate) address: String,
}

pub async fn edit_server_in_instance(
    instance_id: &str,
    server: ServerTarget,
    name: String,
    address: String,
    pack_status: ServerPackStatus,
) -> Result<()> {
    let state = State::get().await?;
    let (instance_id, _) =
        resolve_instance_identity(instance_id, &state).await?;
    let metadata = crate::state::get_instance(&instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    crate::api::instance::synced_servers::update_server(
        &metadata,
        server,
        name,
        address,
        pack_status.into(),
        &state,
    )
    .await
}

pub async fn remove_server_from_instance(
    instance_id: &str,
    server: ServerTarget,
) -> Result<()> {
    let state = State::get().await?;
    let (instance_id, _) =
        resolve_instance_identity(instance_id, &state).await?;
    let metadata = crate::state::get_instance(&instance_id, &state.pool)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    crate::api::instance::synced_servers::remove_server(
        &metadata, server, &state,
    )
    .await
}

pub async fn get_instance_protocol_version(
    instance_id: &str,
) -> Result<Option<ProtocolVersion>> {
    let metadata = crate::api::instance::get(instance_id).await?.ok_or(
        ErrorKind::InputError(format!("could not find instance {instance_id}")),
    )?;
    if metadata.instance.install_stage != InstanceInstallStage::Installed {
        return Ok(None);
    }

    if let Some(protocol_version) =
        metadata.applied_content_set.protocol_version
    {
        return Ok(Some(ProtocolVersion::modern(protocol_version)));
    }
    if let Some(protocol_version) =
        OLD_PROTOCOL_VERSIONS.get(&metadata.applied_content_set.game_version)
    {
        return Ok(Some(*protocol_version));
    }

    let state = State::get().await?;
    let (minecraft, version_index) =
        crate::launcher::resolve_minecraft_manifest(
            &metadata.applied_content_set.game_version,
            &state,
        )
        .await?;
    let version = &minecraft.versions[version_index];

    let loader_version = get_loader_version_from_profile(
        &metadata.applied_content_set.game_version,
        metadata.applied_content_set.loader,
        metadata.applied_content_set.loader_version.as_deref(),
        &state.directories,
    )
    .await?;
    if metadata.applied_content_set.loader != ModLoader::Vanilla
        && loader_version.is_none()
    {
        return Ok(None);
    }

    let version_jar = loader_version
        .as_ref()
        .map_or(version.id.to_string(), |it| {
            format!("{}-{}", version.id.clone(), it.id.clone())
        });

    let state = State::get().await?;
    let client_path = state
        .directories
        .version_dir(&version_jar)
        .join(format!("{version_jar}.jar"));

    if !client_path.exists() {
        return Ok(None);
    }

    let version = launcher::read_protocol_version_from_jar(client_path).await?;
    if version.is_some() {
        crate::state::instances::commands::set_applied_content_set_protocol_version(
            &metadata.instance.id,
            version,
            &state.pool,
        )
        .await?;
    }
    Ok(version.map(ProtocolVersion::modern))
}

pub async fn get_server_status(
    address: &str,
    protocol_version: Option<ProtocolVersion>,
) -> Result<ServerStatus> {
    tracing::debug!(
        "Pinging {address} with protocol version {protocol_version:?}"
    );

    get_server_status_old(address, protocol_version).await
    // get_server_status_new(address, protocol_version).await
}

async fn get_server_status_old(
    address: &str,
    protocol_version: Option<ProtocolVersion>,
) -> Result<ServerStatus> {
    let (original_host, original_port) = parse_server_address(address)?;
    let (host, port) =
        resolve_server_address(original_host, original_port).await?;
    tracing::debug!(
        "Pinging {address} with protocol version {protocol_version:?}"
    );
    server_ping::get_server_status(
        &(&host as &str, port),
        (original_host, original_port),
        protocol_version,
    )
    .await
}

async fn _get_server_status_new(
    address: &str,
    protocol_version: Option<ProtocolVersion>,
) -> Result<ServerStatus> {
    let (address, port) = match address.rsplit_once(':') {
        Some((addr, port)) => {
            let port = port
                .parse::<u16>()
                .context(ErrorKind::InputError("invalid port number".into()))?;
            (addr, port)
        }
        None => (address, 25565),
    };

    let mut builder = async_minecraft_ping::ConnectionConfig::build(address)
        .with_port(port)
        .with_srv_lookup();

    if let Some(version) = protocol_version {
        builder = builder.with_protocol_version(version.version as usize)
    }

    let conn = builder
        .connect()
        .await
        .context(ErrorKind::InputError("failed to connect to server".into()))?;

    let ping_conn = conn
        .status()
        .await
        .context(ErrorKind::InputError("failed to get server status".into()))?;
    let status = &ping_conn.status;
    let description = match &status.description {
        ServerDescription::Plain(text) => {
            serde_json::value::to_raw_value(&text).ok()
        }
        ServerDescription::Object { text } => {
            // TODO: `text` always seems to be empty?
            RawValue::from_string(text.clone()).ok()
        }
    };

    let players = ServerPlayers {
        max: status.players.max,
        online: status.players.online,
        sample: status
            .players
            .sample
            .as_ref()
            .map(|sample| {
                sample
                    .iter()
                    .map(|player| ServerGameProfile {
                        id: player.id.clone(),
                        name: player.name.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };
    let version = ServerVersion {
        name: status.version.name.clone(),
        protocol: status.version.protocol,
        legacy: false,
    };
    let favicon = status.favicon.as_ref().and_then(|url| url.parse().ok());

    let latency = {
        let start = Instant::now();
        let ping_magic = Utc::now().timestamp_millis().cast_unsigned();
        ping_conn
            .ping(ping_magic)
            .await
            .context(ErrorKind::InputError("failed to do ping".into()))?;
        start.elapsed().as_millis() as i64
    };

    Ok(ServerStatus {
        description,
        players: Some(players),
        version: Some(version),
        favicon,
        enforces_secure_chat: false,
        ping: Some(latency),
    })
}

#[cfg(test)]
mod tests {
    use super::backup_world;
    use std::fs;
    use std::io::Read;

    #[tokio::test]
    async fn backup_world_preserves_files_and_leaves_only_completed_zip() {
        let instance = tempfile::tempdir().unwrap();
        let world = instance.path().join("saves/World");
        fs::create_dir_all(world.join("region/nested")).unwrap();
        let level_data = b"world level data\0\xff";
        let region_data: Vec<u8> =
            (0..600_000).map(|index| (index % 251) as u8).collect();
        fs::write(world.join("level.dat"), level_data).unwrap();
        fs::write(world.join("region/nested/r.0.0.mca"), &region_data).unwrap();
        fs::write(world.join("session.lock"), b"excluded root lock").unwrap();
        fs::write(world.join("region/session.lock"), b"excluded nested lock")
            .unwrap();

        let size = backup_world(instance.path(), "World").await.unwrap();

        let backups: Vec<_> = fs::read_dir(instance.path().join("backups"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(backups.len(), 1, "unexpected partial backup artifacts");
        assert_eq!(backups[0].extension().unwrap(), "zip");
        assert_eq!(fs::metadata(&backups[0]).unwrap().len(), size);
        let mut archive =
            zip::ZipArchive::new(fs::File::open(&backups[0]).unwrap()).unwrap();
        assert_eq!(archive.len(), 2);
        let mut names: Vec<_> = archive
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["World/level.dat", "World/region/nested/r.0.0.mca"]);
        for (name, expected) in [
            ("World/level.dat", level_data.as_slice()),
            ("World/region/nested/r.0.0.mca", region_data.as_slice()),
        ] {
            let mut entry = archive.by_name(name).unwrap();
            assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
            let mut actual = Vec::new();
            entry.read_to_end(&mut actual).unwrap();
            assert_eq!(actual, expected);
        }
    }
}
