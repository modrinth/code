use chrono::{DateTime, Utc};
use futures::stream::{self, StreamExt, TryStreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Cursor, Error, ErrorKind as IoErrorKind, copy};
use std::path::{Component, Path, PathBuf};
use tokio::sync::OwnedMutexGuard;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::reconciliation::{
    list_source_screenshots, reconcile_source_screenshots,
    scan_source_screenshots,
};
use crate::event::InstancePayloadType;
use crate::event::emit::emit_instance;
use crate::state::InstanceLocks;
use crate::state::instances::adapters::sqlite::{
    instance_rows::{self, InstanceScreenshotSource},
    screenshot_rows,
};
use crate::util::io;
use crate::{ErrorKind, State};
use anyhow::{Context, bail};

const SCREENSHOTS_DIRECTORY: &str = "screenshots";
const SCREENSHOT_SCAN_CONCURRENCY: usize = 8;

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct ScreenshotKey {
    pub instance_id: String,
    pub file_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct InstanceScreenshot {
    pub id: String,
    pub instance_id: String,
    pub instance_name: String,
    pub file_name: String,
    pub created_at: DateTime<Utc>,
    pub modified_at: i64,
    pub group_id: Option<String>,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotEditSaveMode {
    CreateCopy,
    ReplaceEdit,
}

pub async fn list_screenshots(
    instance_id: &str,
) -> crate::Result<Vec<InstanceScreenshot>> {
    let state = State::get().await?;
    let source =
        instance_rows::get_instance_screenshot_source(instance_id, &state.pool)
            .await?
            .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;

    list_source_screenshots(&state, source).await
}

pub async fn list_synced_screenshots() -> crate::Result<Vec<InstanceScreenshot>>
{
    if !super::super::synced_options::get_global_options()
        .await?
        .screenshots
    {
        return Ok(Vec::new());
    }
    let state = State::get().await?;
    let sources = instance_rows::list_screenshot_sources(&state.pool).await?;
    list_source_screenshot_sets(&state, sources).await
}

pub async fn list_all_screenshots() -> crate::Result<Vec<InstanceScreenshot>> {
    let state = State::get().await?;
    let sources = instance_rows::list_screenshot_sources(&state.pool).await?;
    list_source_screenshot_sets(&state, sources).await
}

async fn list_source_screenshot_sets(
    state: &State,
    sources: Vec<InstanceScreenshotSource>,
) -> crate::Result<Vec<InstanceScreenshot>> {
    let mut screenshots =
        stream::iter(sources.into_iter().map(|source| async move {
            list_source_screenshots(state, source).await
        }))
        .buffer_unordered(SCREENSHOT_SCAN_CONCURRENCY)
        .try_collect::<Vec<Vec<InstanceScreenshot>>>()
        .await?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

    sort_screenshots(&mut screenshots);
    Ok(screenshots)
}

async fn lock_instance_screenshots<'a>(
    instance_locks: &InstanceLocks,
    instance_ids: impl IntoIterator<Item = &'a str>,
) -> Vec<OwnedMutexGuard<()>> {
    let mut locks = Vec::new();
    for instance_id in instance_ids {
        locks.push(instance_locks.lock_screenshots(instance_id).await);
    }
    locks
}

pub async fn delete_screenshots(keys: &[ScreenshotKey]) -> crate::Result<()> {
    ensure_unique_keys(keys)?;
    let state = State::get().await?;
    let mut instance_ids = keys
        .iter()
        .map(|key| key.instance_id.as_str())
        .collect::<Vec<_>>();
    instance_ids.sort_unstable();
    instance_ids.dedup();
    let _locks =
        lock_instance_screenshots(&state.instance_locks, instance_ids).await;

    for key in keys {
        io::remove_file(get_screenshot_path(key).await?).await?;
        screenshot_rows::delete_screenshot_by_key(
            &key.instance_id,
            &key.file_name,
            &state.pool,
        )
        .await?;
    }

    Ok(())
}

pub async fn export_screenshots(
    keys: &[ScreenshotKey],
    export_path: PathBuf,
) -> crate::Result<()> {
    ensure_unique_keys(keys)?;

    if keys.is_empty() {
        bail!(ErrorKind::InputError(
            "at least one screenshot must be selected".to_string(),
        ));
    }

    let state = State::get().await?;

    let mut sources = HashMap::new();
    let mut archive_folders = HashMap::<String, String>::new();
    let mut used_archive_folders = HashSet::new();
    let mut screenshots = Vec::with_capacity(keys.len());

    for key in keys {
        let source = match sources.get(&key.instance_id) {
            Some(source) => source,
            None => {
                let source = instance_rows::get_instance_screenshot_source(
                    &key.instance_id,
                    &state.pool,
                )
                .await?
                .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;

                sources.insert(key.instance_id.clone(), source);
                &sources[&key.instance_id]
            }
        };

        let archive_folder = match archive_folders.get(&key.instance_id) {
            Some(folder) => folder.clone(),
            None => {
                let folder = unique_archive_folder(
                    &sanitize_archive_component(&source.name),
                    &mut used_archive_folders,
                );
                archive_folders.insert(key.instance_id.clone(), folder.clone());

                folder
            }
        };

        let archive_name = format!("{archive_folder}/{}", key.file_name);

        screenshots.push((archive_name, get_screenshot_path(key).await?));
    }

    io::write_batch(move |fs| -> crate::Result<()> {
        let file = fs.create(&export_path)?;
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored);

        for (archive_name, path) in screenshots {
            writer
                .start_file(archive_name, options)
                .map_err(Error::from)?;
            let mut source = fs.open(&path)?;

            copy(&mut source, &mut writer).map_err(io::IOError::from)?;
        }

        writer.finish().map_err(Error::from)?;

        Ok(())
    })
    .await
}

pub async fn move_screenshots(
    keys: &[ScreenshotKey],
    target_instance_id: &str,
) -> crate::Result<Vec<ScreenshotKey>> {
    ensure_unique_keys(keys)?;

    if keys.is_empty() {
        return Ok(Vec::new());
    }

    let state = State::get().await?;
    let mut instance_ids = keys
        .iter()
        .map(|key| key.instance_id.as_str())
        .chain(std::iter::once(target_instance_id))
        .collect::<Vec<_>>();

    instance_ids.sort_unstable();
    instance_ids.dedup();

    let _locks =
        lock_instance_screenshots(&state.instance_locks, instance_ids).await;

    let target_source = instance_rows::get_instance_screenshot_source(
        target_instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown target instance".to_string()))?;

    let instance_dir =
        state.directories.instances_dir().join(target_source.path);

    let target_dir = io::write_batch(move |fs| -> crate::Result<_> {
        let target = source_screenshots_dir(&instance_dir)?;

        fs.create_dir_all(&target)?;

        ensure_directory_is_not_symlink(&target)?;

        Ok(target)
    })
    .await?;

    let mut moved_keys = Vec::with_capacity(keys.len());

    for key in keys {
        if key.instance_id == target_instance_id {
            continue;
        }

        let source_path = get_screenshot_path(key).await?;

        let dir = target_dir.clone();
        let name = key.file_name.clone();
        let target_path =
            io::read_batch(move |_| available_target_path(&dir, &name)).await?;

        io::rename_or_move(&source_path, &target_path)
            .await
            .context(ErrorKind::InputError(
                "could not move screenshot".to_string(),
            ))?;

        let file_name = target_path
            .file_name()
            .and_then(|file_name| file_name.to_str())
            .ok_or(ErrorKind::InputError(
                "could not determine moved screenshot file name".to_string(),
            ))?
            .to_string();

        screenshot_rows::move_screenshot(
            &key.instance_id,
            &key.file_name,
            target_instance_id,
            &file_name,
            &state.pool,
        )
        .await?;

        moved_keys.push(ScreenshotKey {
            instance_id: target_instance_id.to_string(),
            file_name,
        });
    }

    Ok(moved_keys)
}

pub async fn get_screenshot_path(
    key: &ScreenshotKey,
) -> crate::Result<PathBuf> {
    validate_file_name(&key.file_name)?;

    let state = State::get().await?;

    let source = instance_rows::get_instance_screenshot_source(
        &key.instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;

    let instance_dir = state.directories.instances_dir().join(source.path);
    let file_name = key.file_name.clone();

    io::read_batch(move |_| {
        let dir = source_screenshots_dir(&instance_dir)?;

        screenshot_path(&dir, &file_name)
    })
    .await
}

fn screenshot_path(dir: &Path, file_name: &str) -> crate::Result<PathBuf> {
    let requested_path = dir.join(file_name);
    let metadata = io::ReadIo.symlink_metadata(&requested_path)?;

    if !metadata.is_file() {
        bail!(ErrorKind::InputError(
            "screenshot must be a regular file".to_string(),
        ));
    }

    let canonical_path = io::canonicalize(&requested_path)?;

    if !canonical_path.starts_with(dir) {
        bail!(ErrorKind::InputError(
            "screenshot path is outside the instance screenshots directory"
                .to_string(),
        ));
    }

    Ok(canonical_path)
}

pub async fn save_edited_screenshot(
    key: ScreenshotKey,
    png_bytes: Vec<u8>,
    mode: ScreenshotEditSaveMode,
) -> crate::Result<InstanceScreenshot> {
    validate_file_name(&key.file_name)?;

    let state = State::get().await?;

    let source = instance_rows::get_instance_screenshot_source(
        &key.instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;

    let _lock = state.instance_locks.lock_screenshots(&source.id).await;

    let scanned = scan_source_screenshots(&state.directories, &source).await?;

    let current =
        reconcile_source_screenshots(&state, &source, scanned).await?;

    let source_screenshot = current
        .iter()
        .find(|screenshot| screenshot.file_name == key.file_name)
        .ok_or(ErrorKind::InputError("unknown screenshot".to_string()))?;

    let source_row = screenshot_rows::get_screenshot_by_key(
        &key.instance_id,
        &key.file_name,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown screenshot".to_string()))?;

    let source_path = source_screenshot.path.clone();
    let (source_dimensions, edited_dimensions, png_bytes) =
        io::read_batch(move |fs| {
            let source = fs.open(&source_path)?;

            let source_dimensions = image::ImageReader::with_format(
                BufReader::new(source),
                image::ImageFormat::Png,
            )
            .into_dimensions()
            .context(ErrorKind::InputError(
                "could not read screenshot dimensions".to_string(),
            ))?;

            let edited_dimensions = validate_png_dimensions(&png_bytes)?;

            Ok::<_, crate::Error>((
                source_dimensions,
                edited_dimensions,
                png_bytes,
            ))
        })
        .await?;

    if edited_dimensions.0 > source_dimensions.0
        || edited_dimensions.1 > source_dimensions.1
    {
        bail!(ErrorKind::InputError(format!(
            "edited screenshot dimensions cannot exceed {}x{}",
            source_dimensions.0, source_dimensions.1,
        )));
    }

    let instance_dir = state.directories.instances_dir().join(&source.path);
    let name = source_row.file_name.clone();
    let original = source_screenshot.path.clone();
    let copy_group = matches!(mode, ScreenshotEditSaveMode::CreateCopy);

    let target_path = io::read_batch(move |_| {
        let dir = source_screenshots_dir(&instance_dir)?;

        if copy_group {
            available_target_path(&dir, &name)
        } else {
            Ok(original)
        }
    })
    .await?;

    let target_file_name = target_path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .ok_or(ErrorKind::InputError(
            "could not determine edited screenshot file name".to_string(),
        ))?
        .to_string();

    let path = target_path.clone();

    let hash = io::write_batch(move |fs| {
        fs.write(&path, &png_bytes)?;

        Ok::<_, io::IOError>(
            (!copy_group)
                .then(|| (png_bytes.len(), io::sha1_bytes(&png_bytes))),
        )
    })
    .await?;

    if let Some((file_size, content_hash)) = hash {
        let file_size =
            i64::try_from(file_size).context(ErrorKind::InputError(
                "screenshot is too large to index".to_string(),
            ))?;

        let mut source_row = source_row.clone();
        source_row.content_hash = content_hash;
        source_row.file_size = file_size;
        let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;

        screenshot_rows::update_screenshot(&source_row, &mut tx).await?;
        tx.commit().await?;
    }

    let scanned = scan_source_screenshots(&state.directories, &source).await?;

    let reconciled =
        reconcile_source_screenshots(&state, &source, scanned).await?;

    let mut saved = reconciled
        .into_iter()
        .find(|screenshot| screenshot.file_name == target_file_name)
        .ok_or(ErrorKind::InputError(
            "could not index edited screenshot".to_string(),
        ))?;

    if copy_group {
        let result: crate::Result<()> = async {
            let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
            screenshot_rows::copy_group_membership(
                &source_row.id,
                &saved.id,
                &mut tx,
            )
            .await?;

            tx.commit().await?;
            Ok(())
        }
        .await;

        if let Err(error) = result {
            let _ = io::remove_file(&target_path).await;
            let _ = screenshot_rows::delete_screenshot_by_key(
                &source.id,
                &target_file_name,
                &state.pool,
            )
            .await;

            return Err(error);
        }
    }

    let mut saved_row = screenshot_rows::get_screenshot_by_key(
        &saved.instance_id,
        &saved.file_name,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError(
        "could not load edited screenshot".to_string(),
    ))?;

    if !copy_group {
        let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;

        if saved_row.created_at != source_row.created_at {
            saved_row.created_at = source_row.created_at;
            screenshot_rows::update_screenshot(&saved_row, &mut tx).await?;

            saved.created_at = DateTime::from_timestamp_millis(
                source_row.created_at,
            )
            .ok_or(ErrorKind::InputError(
                "screenshot creation time is out of range".to_string(),
            ))?;
        }

        tx.commit().await?;
    }

    saved.modified_at = saved_row.modified_at;
    saved.group_id = saved_row.group_id;

    let _ = emit_instance(
        &saved.instance_id,
        InstancePayloadType::ScreenshotsUpdated,
    )
    .await;

    Ok(saved)
}

pub(super) fn source_screenshots_dir(
    instance_dir: &Path,
) -> crate::Result<PathBuf> {
    let path = io::canonicalize(instance_dir)?.join(SCREENSHOTS_DIRECTORY);

    let directory = match io::canonicalize(&path) {
        Ok(path) => path,
        Err(error) if error.kind() == IoErrorKind::NotFound => path,
        Err(error) => return Err(error.into()),
    };

    ensure_directory_is_not_symlink(&directory)?;

    Ok(directory)
}

fn ensure_directory_is_not_symlink(path: &Path) -> crate::Result<()> {
    match io::ReadIo.symlink_metadata_if_exists(path)? {
        Some(metadata) if metadata.is_symlink() => {
            bail!(ErrorKind::InputError(
                "instance screenshots directory cannot be a symbolic link"
                    .to_string(),
            ))
        }
        Some(metadata) if !metadata.is_dir() => bail!(ErrorKind::InputError(
            "instance screenshots path must be a directory".to_string(),
        )),
        _ => Ok(()),
    }
}

fn available_target_path(
    target_dir: &Path,
    file_name: &str,
) -> crate::Result<PathBuf> {
    validate_file_name(file_name)?;

    let original = target_dir.join(file_name);

    if !io::ReadIo.exists(&original)? {
        return Ok(original);
    }

    let path = Path::new(file_name);
    let stem = path.file_stem().and_then(|value| value.to_str()).unwrap();
    let extension = path.extension().and_then(|value| value.to_str()).unwrap();

    for suffix in 1_u32.. {
        let candidate =
            target_dir.join(format!("{stem} ({suffix}).{extension}"));

        if !io::ReadIo.exists(&candidate)? {
            return Ok(candidate);
        }
    }

    unreachable!()
}

fn validate_png_dimensions(bytes: &[u8]) -> crate::Result<(u32, u32)> {
    let validate = || -> Result<_, png::DecodingError> {
        let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
        let dimensions = (reader.info().width, reader.info().height);
        while reader.next_row()?.is_some() {}
        reader.finish()?;
        Ok(dimensions)
    };
    validate().context(ErrorKind::InputError(
        "could not decode screenshot as PNG".to_string(),
    ))
}

fn ensure_unique_keys(keys: &[ScreenshotKey]) -> crate::Result<()> {
    let mut unique = HashSet::new();
    if keys.iter().all(|key| unique.insert(key)) {
        return Ok(());
    }

    bail!(ErrorKind::InputError(
        "screenshot selection contains duplicates".to_string(),
    ))
}

fn validate_file_name(file_name: &str) -> crate::Result<()> {
    let path = Path::new(file_name);
    let mut components = path.components();
    let is_single_file =
        matches!(components.next(), Some(Component::Normal(_)))
            && components.next().is_none();

    if !is_single_file || !has_png_extension(path) {
        bail!(ErrorKind::InputError(
            "invalid screenshot file name".to_string(),
        ));
    }

    Ok(())
}

pub(super) fn has_png_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
}

pub(super) fn sort_screenshots(screenshots: &mut [InstanceScreenshot]) {
    screenshots.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| left.instance_name.cmp(&right.instance_name))
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
}

fn sanitize_archive_component(value: &str) -> String {
    let sanitized = value
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => character,
        })
        .collect::<String>();

    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "Instance".to_string()
    } else {
        sanitized
    }
}

fn unique_archive_folder(
    base: &str,
    used_folders: &mut HashSet<String>,
) -> String {
    if used_folders.insert(base.to_string()) {
        return base.to_string();
    }

    for suffix in 2_u32.. {
        let candidate = format!("{base} ({suffix})");
        if used_folders.insert(candidate.clone()) {
            return candidate;
        }
    }

    unreachable!()
}
