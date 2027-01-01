use crate::state::{InstanceInstallStage, InstanceMetadata, SyncedOption};
use crate::util::io;
use crate::{ErrorKind, State};
use quartz_nbt::NbtCompound;
#[cfg(windows)]
use std::fs::hard_link;
use std::fs::read_link;
use std::io::{BufReader, Read};
#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file;
use std::path::{Path, PathBuf};

pub(in crate::api::instance) struct SyncCheckpoint {
    pub expected_sha1: String,
    pub merge_base: Option<Vec<u8>>,
    pub source_revision: i64,
    pub status: CheckpointStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::api::instance) enum CheckpointStatus {
    Pending,
    Ready,
}

impl CheckpointStatus {
    fn from_str(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "ready" => Some(Self::Ready),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::api::instance) enum LinkMode {
    Symbolic,
    #[cfg(windows)]
    Hard,
    #[cfg(windows)]
    Copy,
}

impl LinkMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Symbolic => "symbolic",
            #[cfg(windows)]
            Self::Hard => "hard",
            #[cfg(windows)]
            Self::Copy => "copy",
        }
    }
}

pub(in crate::api::instance) fn safe_instance_id(instance_id: &str) -> String {
    instance_id.replace([':', '/', '\\'], "_")
}

pub(in crate::api::instance) fn instance_dir(
    metadata: &InstanceMetadata,
    state: &State,
) -> PathBuf {
    state
        .directories
        .instances_dir()
        .join(&metadata.instance.path)
}

pub(in crate::api::instance) fn sync_files_are_protected(
    metadata: &InstanceMetadata,
) -> bool {
    matches!(
        metadata.instance.install_stage,
        InstanceInstallStage::MinecraftInstalling
            | InstanceInstallStage::PackInstalling
    )
}

pub(in crate::api::instance) async fn instance_is_running(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<bool> {
    crate::state::instance_has_running_process(&metadata.instance.id, state)
        .await
}

pub(in crate::api::instance) fn option_can_apply_while_running(
    option: SyncedOption,
) -> bool {
    matches!(
        option,
        SyncedOption::GameOptions
            | SyncedOption::Screenshots
            | SyncedOption::ResourcePacks
    )
}

pub(in crate::api::instance) fn instance_option_enabled(
    metadata: &InstanceMetadata,
    option: SyncedOption,
) -> bool {
    match option {
        SyncedOption::GameOptions => metadata.synced_options.game_options,
        SyncedOption::CommandHistory => metadata.synced_options.command_history,
        SyncedOption::MultiplayerServers => {
            metadata.synced_options.multiplayer_servers
        }
        SyncedOption::CreativeHotbars => {
            metadata.synced_options.creative_hotbars
        }
        SyncedOption::Screenshots => metadata.synced_options.screenshots,
        SyncedOption::ResourcePacks => metadata.synced_options.resource_packs,
        SyncedOption::DataPacks => metadata.synced_options.data_packs,
    }
}

pub(in crate::api::instance) async fn ensure_link(
    source: &Path,
    target: &Path,
) -> crate::Result<LinkMode> {
    io::commit(|fs| {
        if read_link(target).is_ok_and(|link| link == source) {
            return Ok(LinkMode::Symbolic);
        }

        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        fs.create_dir_all(parent)?;
        let staging = fs.temporary_dir_in(parent)?;
        let staged = staging.path().join("link");

        let mode = stage_link(fs, source, &staged)?;
        fs.rename(&staged, target)?;
        Ok(mode)
    })
    .await
}

#[cfg(unix)]
fn stage_link(
    _fs: &io::WriteIo,
    source: &Path,
    dest: &Path,
) -> crate::Result<LinkMode> {
    symlink(source, dest)?;
    Ok(LinkMode::Symbolic)
}

#[cfg(windows)]
fn stage_link(
    fs: &io::WriteIo,
    source: &Path,
    dest: &Path,
) -> crate::Result<LinkMode> {
    if symlink_file(source, dest).is_ok() {
        return Ok(LinkMode::Symbolic);
    }
    if hard_link(source, dest).is_ok() {
        return Ok(LinkMode::Hard);
    }
    fs.copy(source, dest)?;
    Ok(LinkMode::Copy)
}

/// Replaces the link with a local copy.
/// Both `source` and `target` may be untrusted symlinks.
pub(in crate::api::instance) async fn detach_link(
    source: &Path,
    target: &Path,
    state: &State,
) -> crate::Result<()> {
    let Some(metadata) = io::symlink_metadata_if_exists(target).await? else {
        return Ok(());
    };

    let source = source.to_owned();
    let path = target.to_owned();
    let synced_dir = state.directories.synced_options_dir();

    let temporary = io::write_batch(move |fs| -> crate::Result<_> {
        let contents = if metadata.is_symlink() {
            let linked = read_link(&path).unwrap_or_default();
            let synced_path = [linked.as_path(), &source]
                .into_iter()
                .find_map(|path| path.strip_prefix(&synced_dir).ok());

            synced_path.map_or(Ok(None), |path| {
                io::optional(fs.read_no_follow(&synced_dir, path))
            })?
        } else {
            let (Some(dir), Some(name)) = (path.parent(), path.file_name())
            else {
                return Err(ErrorKind::InputError(format!(
                    "invalid link path {}",
                    path.display()
                ))
                .into());
            };

            Some(fs.read_no_follow(dir, Path::new(name))?)
        };

        Ok(contents
            .map(|bytes| fs.stage_bytes(&path, &bytes))
            .transpose()?)
    })
    .await?;

    if let Some(temporary) = temporary {
        io::persist(temporary, target, false).await?;
    } else {
        io::remove_file(target).await?;
    }
    Ok(())
}

pub(in crate::api::instance) async fn begin_checkpoint(
    instance_id: &str,
    option: SyncedOption,
    variant: &str,
    expected_sha1: &str,
    merge_base: Option<&[u8]>,
    source_revision: i64,
    state: &State,
) -> crate::Result<()> {
    let option_name = option.as_str();
    sqlx::query!(
        "
		INSERT INTO instance_sync_checkpoints
			(instance_id, feature, variant, expected_sha1, merge_base,
			 source_revision, status, link_mode)
		VALUES (?, ?, ?, ?, ?, ?, 'pending', NULL)
		ON CONFLICT(instance_id, feature, variant) DO UPDATE SET
			expected_sha1 = excluded.expected_sha1,
			merge_base = excluded.merge_base,
			source_revision = excluded.source_revision,
			status = 'pending',
			link_mode = NULL
		",
        instance_id,
        option_name,
        variant,
        expected_sha1,
        merge_base,
        source_revision,
    )
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub(in crate::api::instance) async fn finish_checkpoint(
    instance_id: &str,
    option: SyncedOption,
    variant: &str,
    mode: LinkMode,
    state: &State,
) -> crate::Result<()> {
    let option_name = option.as_str();
    let link_mode = mode.as_str();
    sqlx::query!(
        "
		UPDATE instance_sync_checkpoints
		SET status = 'ready', link_mode = ?
		WHERE instance_id = ? AND feature = ? AND variant = ?
		",
        link_mode,
        instance_id,
        option_name,
        variant,
    )
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub(in crate::api::instance) async fn finish_plain_checkpoint(
    instance_id: &str,
    option: SyncedOption,
    variant: &str,
    state: &State,
) -> crate::Result<()> {
    let option_name = option.as_str();
    sqlx::query!(
        "
		UPDATE instance_sync_checkpoints
		SET status = 'ready', link_mode = NULL
		WHERE instance_id = ? AND feature = ? AND variant = ?
		",
        instance_id,
        option_name,
        variant,
    )
    .execute(&state.pool)
    .await?;
    Ok(())
}

pub(in crate::api::instance) async fn checkpoint(
    instance_id: &str,
    option: SyncedOption,
    variant: &str,
    state: &State,
) -> crate::Result<Option<SyncCheckpoint>> {
    let option_name = option.as_str();
    let row = sqlx::query!(
        r#"
		SELECT expected_sha1, merge_base,
			source_revision AS "source_revision!: i64", status
		FROM instance_sync_checkpoints
		WHERE instance_id = ? AND feature = ? AND variant = ?
		"#,
        instance_id,
        option_name,
        variant,
    )
    .fetch_optional(&state.pool)
    .await?;
    row.map(|row| {
        Ok(SyncCheckpoint {
            expected_sha1: row.expected_sha1,
            merge_base: row.merge_base,
            source_revision: row.source_revision,
            status: CheckpointStatus::from_str(&row.status).ok_or(
                ErrorKind::InputError(format!(
                    "unknown sync checkpoint status {}",
                    row.status
                )),
            )?,
        })
    })
    .transpose()
}

pub(in crate::api::instance) async fn read_nbt_file(
    path: &Path,
) -> crate::Result<NbtCompound> {
    let path = path.to_owned();
    io::read_batch(move |fs| read_nbt(BufReader::new(fs.open(&path)?))).await
}

pub(in crate::api::instance) fn read_nbt(
    mut reader: impl Read,
) -> crate::Result<NbtCompound> {
    let (root, _) = quartz_nbt::io::read_nbt(
        &mut reader,
        quartz_nbt::io::Flavor::Uncompressed,
    )?;
    Ok(root)
}

pub(in crate::api::instance) fn nbt_to_bytes(
    root: &NbtCompound,
) -> crate::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    quartz_nbt::io::write_nbt(
        &mut bytes,
        None,
        root,
        quartz_nbt::io::Flavor::Uncompressed,
    )?;
    Ok(bytes)
}

pub(in crate::api::instance) fn nbt_from_bytes(
    bytes: Vec<u8>,
) -> crate::Result<NbtCompound> {
    read_nbt(bytes.as_slice())
}
