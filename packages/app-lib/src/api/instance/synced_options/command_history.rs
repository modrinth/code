use super::COMMAND_HISTORY_FILE;
use super::files::{
    CheckpointStatus, begin_checkpoint, checkpoint, ensure_link,
    finish_checkpoint, instance_dir,
};
use super::orchestration::{
    create_synced_directories, option_effective, synced_options_path,
};
use crate::State;
use crate::state::{InstanceMetadata, SyncedOption};
use crate::util::io;
use std::path::PathBuf;

const COMMAND_HISTORY_LIMIT: usize = 50;

pub async fn get_command_history() -> crate::Result<String> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    super::orchestration::capture_sources(
        &state,
        &[SyncedOption::CommandHistory],
    )
    .await?;
    let path = command_history_path(&state);
    if !path.exists() {
        return Ok(String::new());
    }
    Ok(String::from_utf8_lossy(&io::read(path).await?).into_owned())
}

pub async fn set_command_history(contents: &str) -> crate::Result<String> {
    let state = State::get().await?;
    let _guard = state.synced_options.lock().await;
    super::orchestration::capture_sources(
        &state,
        &[SyncedOption::CommandHistory],
    )
    .await?;
    create_synced_directories(&state).await?;
    let normalized = normalize_command_history(contents);
    io::write(command_history_path(&state), normalized.as_bytes()).await?;
    Ok(normalized)
}

pub(super) async fn ensure_command_history(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    create_synced_directories(state).await?;
    let canonical = command_history_path(state);
    if !canonical.exists() {
        let local = instance_dir(metadata, state).join(COMMAND_HISTORY_FILE);
        let contents = if local.exists() {
            String::from_utf8_lossy(&io::read(&local).await?).into_owned()
        } else {
            String::new()
        };

        io::write(&canonical, normalize_command_history(&contents)).await?;
    }

    let target = instance_dir(metadata, state).join(COMMAND_HISTORY_FILE);
    let canonical_bytes = io::read(&canonical).await?;
    let expected = io::sha1_bytes(&canonical_bytes);

    begin_checkpoint(
        &metadata.instance.id,
        SyncedOption::CommandHistory,
        "default",
        &expected,
        None,
        0,
        state,
    )
    .await?;
    let mode = ensure_link(&canonical, &target).await?;
    finish_checkpoint(
        &metadata.instance.id,
        SyncedOption::CommandHistory,
        "default",
        mode,
        state,
    )
    .await
}

pub(super) async fn reconcile_command_history(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    if option_effective(metadata, SyncedOption::CommandHistory, state).await? {
        capture_history(metadata, state).await?;
        ensure_command_history(metadata, state).await?;
    }
    Ok(())
}

pub(super) async fn capture_history(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    if super::files::instance_is_running(metadata, state).await? {
        return Ok(());
    }
    let local = instance_dir(metadata, state).join(COMMAND_HISTORY_FILE);
    if !local.try_exists()? {
        return Ok(());
    }
    let symlink = tokio::fs::symlink_metadata(&local)
        .await
        .map(|metadata| metadata.file_type().is_symlink())
        .unwrap_or(false);
    let current_checkpoint = checkpoint(
        &metadata.instance.id,
        SyncedOption::CommandHistory,
        "default",
        state,
    )
    .await?;

    if symlink
        || current_checkpoint
            .as_ref()
            .is_none_or(|value| value.status == CheckpointStatus::Pending)
    {
        return Ok(());
    }
    let (_, actual) = io::sha1_file(&local).await?;
    if current_checkpoint.is_some_and(|c| c.expected_sha1 != actual) {
        let bytes = io::read(&local).await?;
        io::write(
            command_history_path(state),
            normalize_command_history(&String::from_utf8_lossy(&bytes)),
        )
        .await?;
        begin_checkpoint(
            &metadata.instance.id,
            SyncedOption::CommandHistory,
            "default",
            &actual,
            None,
            0,
            state,
        )
        .await?;
        super::files::finish_plain_checkpoint(
            &metadata.instance.id,
            SyncedOption::CommandHistory,
            "default",
            state,
        )
        .await?;
    }
    Ok(())
}

pub(super) fn normalize_command_history(contents: &str) -> String {
    let lines = contents.lines().collect::<Vec<_>>();
    let start = lines.len().saturating_sub(COMMAND_HISTORY_LIMIT);
    let mut normalized = lines[start..].join("\n");
    if !normalized.is_empty() {
        normalized.push('\n');
    }
    normalized
}

pub(super) async fn merge_command_history_from_instance(
    metadata: &InstanceMetadata,
    state: &State,
) -> crate::Result<()> {
    let canonical_path = command_history_path(state);
    let canonical = if canonical_path.exists() {
        String::from_utf8_lossy(&io::read(&canonical_path).await?).into_owned()
    } else {
        String::new()
    };
    let local_path = instance_dir(metadata, state).join(COMMAND_HISTORY_FILE);
    let local = if local_path.exists() {
        String::from_utf8_lossy(&io::read(&local_path).await?).into_owned()
    } else {
        String::new()
    };
    let canonical_lines = canonical.lines().collect::<Vec<_>>();
    let available = COMMAND_HISTORY_LIMIT.saturating_sub(canonical_lines.len());
    let mut seen = canonical_lines
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    let mut imported = Vec::new();
    for line in local.lines().rev() {
        if imported.len() == available {
            break;
        }
        if seen.insert(line) {
            imported.push(line);
        }
    }
    imported.reverse();
    imported.extend(canonical_lines);
    let merged = normalize_command_history(&imported.join("\n"));
    if merged != normalize_command_history(&canonical) {
        io::write(&canonical_path, merged).await?;
    }
    Ok(())
}

pub(super) fn command_history_path(state: &State) -> PathBuf {
    synced_options_path(state).join(COMMAND_HISTORY_FILE)
}
