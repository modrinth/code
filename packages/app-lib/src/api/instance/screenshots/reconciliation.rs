use super::operations::{
    InstanceScreenshot, has_png_extension, sort_screenshots,
    source_screenshots_dir, validate_file_name,
};
use crate::state::instances::adapters::sqlite::{
    instance_rows::InstanceScreenshotSource,
    screenshot_rows::{self, ScreenshotRow},
};
use crate::util::io;
use crate::{ErrorKind, State};
use anyhow::Context;
use chrono::{DateTime, Utc};
use futures::stream::{self, StreamExt, TryStreamExt};
use std::collections::HashMap;
use std::io::ErrorKind as IoErrorKind;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const SCREENSHOT_HASH_CONCURRENCY: usize = 8;

struct ScannedScreenshot {
    file_name: String,
    created_at: DateTime<Utc>,
    modified_at: i64,
    file_size: i64,
    path: PathBuf,
}

struct ResolvedScreenshot {
    scanned: ScannedScreenshot,
    row: ScreenshotRow,
    is_new: bool,
    changed: bool,
}

fn resolve_scanned_screenshot(
    source: &InstanceScreenshotSource,
    scanned: ScannedScreenshot,
    content_hash: String,
    matched: Option<ScreenshotRow>,
) -> ResolvedScreenshot {
    let (mut row, is_new) = match matched {
        Some(row) => (row, false),
        None => (
            ScreenshotRow {
                id: Uuid::new_v4().to_string(),
                instance_id: source.id.clone(),
                file_name: scanned.file_name.clone(),
                content_hash: content_hash.clone(),
                file_size: scanned.file_size,
                modified_at: scanned.modified_at,
                created_at: scanned.created_at.timestamp_millis(),
                group_id: None,
            },
            true,
        ),
    };
    let changed = !is_new
        && (row.file_name != scanned.file_name
            || row.content_hash != content_hash
            || row.file_size != scanned.file_size
            || row.modified_at != scanned.modified_at
            || row.created_at != scanned.created_at.timestamp_millis());
    row.instance_id.clone_from(&source.id);
    row.file_name.clone_from(&scanned.file_name);
    row.content_hash = content_hash;
    row.file_size = scanned.file_size;
    row.modified_at = scanned.modified_at;
    row.created_at = scanned.created_at.timestamp_millis();

    ResolvedScreenshot {
        scanned,
        row,
        is_new,
        changed,
    }
}

pub(in crate::api::instance) async fn list_source_screenshots(
    state: &State,
    source: InstanceScreenshotSource,
) -> crate::Result<(Vec<InstanceScreenshot>, bool)> {
    let id = source.id.clone();
    state
        .scans
        .screenshots
        .run(&id, "screenshots", || async {
            let _lock = state.instance_locks.lock_screenshots(&source.id).await;
            if state.scans.screenshots_protected(&id, state).await? {
                return cached_screenshots(state, &source).await;
            }
            reconcile_source_screenshots(state, &source).await
        })
        .await
}

async fn cached_screenshots(
    state: &State,
    source: &InstanceScreenshotSource,
) -> crate::Result<(Vec<InstanceScreenshot>, bool)> {
    let folder = source_screenshots_dir(
        &state.directories.instances_dir().join(&source.path),
    )?;
    let mut cached = screenshot_rows::list_screenshots(&source.id, &state.pool)
        .await?
        .into_iter()
        .map(|row| InstanceScreenshot {
            id: row.id,
            instance_id: source.id.clone(),
            instance_name: source.name.clone(),
            path: folder.join(&row.file_name),
            file_name: row.file_name,
            created_at: DateTime::from_timestamp_millis(row.created_at)
                .unwrap_or_default(),
            modified_at: row.modified_at,
            group_id: row.group_id,
        })
        .collect::<Vec<_>>();
    sort_screenshots(&mut cached);
    Ok((cached, false))
}

fn scan_screenshots_dir(
    screenshots_dir: &Path,
) -> crate::Result<Option<Vec<ScannedScreenshot>>> {
    let entries = match io::ReadIo.read_dir(screenshots_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == IoErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };

    let mut screenshots = Vec::new();

    for entry in entries {
        let entry = entry?;

        if !entry.file_type()?.is_file() {
            continue;
        }

        let path = entry.path();

        if !has_png_extension(&path) {
            continue;
        }

        let Some(file_name) = entry.file_name().to_str().map(str::to_owned)
        else {
            continue;
        };

        let metadata = entry.metadata()?;
        let modified = metadata.modified()?;

        let created_at =
            DateTime::<Utc>::from(metadata.created().unwrap_or(modified));
        let modified_at = DateTime::<Utc>::from(modified).timestamp_millis();

        let file_size =
            i64::try_from(metadata.len()).context(ErrorKind::InputError(
                "screenshot is too large to index".to_string(),
            ))?;

        screenshots.push(ScannedScreenshot {
            file_name,
            created_at,
            modified_at,
            file_size,
            path,
        });
    }

    Ok(Some(screenshots))
}

pub(super) async fn reconcile_source_screenshots(
    state: &State,
    source: &InstanceScreenshotSource,
) -> crate::Result<(Vec<InstanceScreenshot>, bool)> {
    let instance_dir = state.directories.instances_dir().join(&source.path);
    let Some(scanned) = io::read_batch(move |fs| {
        fs.metadata(&instance_dir)?;
        scan_screenshots_dir(&source_screenshots_dir(&instance_dir)?)
    })
    .await?
    else {
        return Ok((Vec::new(), false));
    };
    let existing =
        screenshot_rows::list_screenshots(&source.id, &state.pool).await?;
    let mut unmatched_by_name = existing
        .into_iter()
        .map(|row| (row.file_name.clone(), row))
        .collect::<HashMap<_, _>>();
    let mut resolved = Vec::with_capacity(scanned.len());
    let mut needs_hash = Vec::new();

    for scanned in scanned {
        match unmatched_by_name.remove(&scanned.file_name) {
            Some(row)
                if row.file_size == scanned.file_size
                    && row.modified_at == scanned.modified_at
                    && row.created_at
                        == scanned.created_at.timestamp_millis() =>
            {
                resolved.push(ResolvedScreenshot {
                    scanned,
                    row,
                    is_new: false,
                    changed: false,
                });
            }
            matched => needs_hash.push((scanned, matched)),
        }
    }

    let hashed = stream::iter(needs_hash.into_iter().map(
        |(mut scanned, matched)| async move {
            let (file_size, content_hash) =
                io::sha1_file(&scanned.path).await?;

            scanned.file_size =
                i64::try_from(file_size).context(ErrorKind::InputError(
                    "screenshot is too large to index".to_string(),
                ))?;

            Ok::<_, crate::Error>((scanned, content_hash, matched))
        },
    ))
    .buffer_unordered(SCREENSHOT_HASH_CONCURRENCY)
    .try_collect::<Vec<_>>()
    .await?;

    let mut unmatched_by_hash =
        HashMap::<(String, i64), Vec<ScreenshotRow>>::new();
    for row in unmatched_by_name.into_values() {
        unmatched_by_hash
            .entry((row.content_hash.clone(), row.file_size))
            .or_default()
            .push(row);
    }

    for (scanned, content_hash, matched_by_name) in hashed {
        if let Some(row) = matched_by_name {
            resolved.push(resolve_scanned_screenshot(
                source,
                scanned,
                content_hash,
                Some(row),
            ));
            continue;
        }

        let hash_key = (content_hash.clone(), scanned.file_size);
        let matched = unmatched_by_hash.get_mut(&hash_key).and_then(|rows| {
            if rows.is_empty() {
                return None;
            }
            let created_at = scanned.created_at.timestamp_millis();
            let index = rows
                .iter()
                .position(|row| {
                    row.modified_at == scanned.modified_at
                        && row.created_at == created_at
                })
                .unwrap_or(rows.len() - 1);
            Some(rows.swap_remove(index))
        });
        resolved.push(resolve_scanned_screenshot(
            source,
            scanned,
            content_hash,
            matched,
        ));
    }

    let mut removed = unmatched_by_hash
        .into_values()
        .flatten()
        .collect::<Vec<_>>();
    if !removed.is_empty() {
        let instance_dir = state.directories.instances_dir().join(&source.path);
        removed = io::read_batch(move |fs| -> crate::Result<_> {
            let folder = source_screenshots_dir(&instance_dir)?;
            let mut missing = Vec::new();
            for row in removed {
                validate_file_name(&row.file_name)?;
                if fs
                    .symlink_metadata_if_exists(&folder.join(&row.file_name))?
                    .is_none()
                {
                    missing.push(row);
                }
            }
            fs.metadata(&folder)?;
            Ok(missing)
        })
        .await?;
    }
    let changed = !removed.is_empty()
        || resolved.iter().any(|item| item.changed || item.is_new);
    if changed {
        if state.scans.screenshots_protected(&source.id, state).await? {
            return cached_screenshots(state, source).await;
        }
        let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
        for row in removed {
            screenshot_rows::delete_screenshot(&row.id, &mut tx).await?;
        }
        for screenshot in &resolved {
            if !screenshot.is_new && screenshot.changed {
                let mut row = screenshot.row.clone();
                row.file_name = Uuid::new_v4().to_string();
                screenshot_rows::update_screenshot(&row, &mut tx).await?;
            }
        }
        for screenshot in &resolved {
            if screenshot.is_new {
                screenshot_rows::insert_screenshot(&screenshot.row, &mut tx)
                    .await?;
            } else if screenshot.changed {
                screenshot_rows::update_screenshot(&screenshot.row, &mut tx)
                    .await?;
            }
        }
        tx.commit().await?;
    }

    let mut screenshots = resolved
        .into_iter()
        .map(|screenshot| InstanceScreenshot {
            id: screenshot.row.id,
            instance_id: source.id.clone(),
            instance_name: source.name.clone(),
            file_name: screenshot.scanned.file_name,
            created_at: screenshot.scanned.created_at,
            modified_at: screenshot.row.modified_at,
            group_id: screenshot.row.group_id,
            path: screenshot.scanned.path,
        })
        .collect::<Vec<_>>();
    sort_screenshots(&mut screenshots);
    Ok((screenshots, changed))
}
