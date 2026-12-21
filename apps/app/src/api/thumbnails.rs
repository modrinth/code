use std::io::{BufReader, BufWriter, Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use anyhow::bail;
use image::{DynamicImage, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use tauri::{Manager, Runtime};
use tauri_plugin_fs::FsExt;
use theseus::prelude::io;
use tokio::sync::{Semaphore, SemaphorePermit};

use super::Result;
use super::utils::tauri_convert_file_src;

static THUMBNAIL_WORKER: Semaphore = Semaphore::const_new(1);
static GENERATED_THUMBNAILS: AtomicUsize = AtomicUsize::new(0);
const CACHE_LIMIT: u64 = 128 * 1024 * 1024;

#[tauri::command]
pub async fn get_image_thumbnail<R: Runtime>(
    app: tauri::AppHandle<R>,
    path: PathBuf,
    size: u32,
) -> Result<String> {
    let cache = theseus::State::get()
        .await?
        .directories
        .caches_dir()
        .join("thumbnails-v1");

    let size = size.clamp(32, 512);
    let mut permit = None;

    loop {
        let app = app.clone();
        let path = path.clone();
        let directory = cache.clone();

        let thumbnail = io::read_batch(move |fs| {
            load_thumbnail(fs, &app, &path, &directory, size, permit)
        })
        .await?;

        match thumbnail {
            Thumbnail::Cached(url) => return Ok(url),
            Thumbnail::Busy => permit = Some(THUMBNAIL_WORKER.acquire().await?),
            Thumbnail::Generated {
                target,
                image,
                permit,
            } => {
                let url = io::write_batch(move |fs| {
                    let _permit = permit;

                    save_thumbnail(fs, &cache, &target, image)
                })
                .await?;

                return Ok(url);
            }
        }
    }
}

enum Thumbnail {
    Cached(String),
    Busy,
    Generated {
        target: PathBuf,
        image: DynamicImage,
        permit: SemaphorePermit<'static>,
    },
}

fn load_thumbnail<R: Runtime>(
    fs: &io::ReadIo,
    app: &tauri::AppHandle<R>,
    path: &Path,
    cache: &Path,
    size: u32,
    permit: Option<SemaphorePermit<'static>>,
) -> anyhow::Result<Thumbnail> {
    let path = io::canonicalize(path)?;

    if !app.asset_protocol_scope().is_allowed(&path)
        && !app.fs_scope().is_allowed(&path)
    {
        bail!(Error::new(
            ErrorKind::PermissionDenied,
            "Image is outside the permitted scope",
        ));
    }

    let metadata = fs.metadata(&path)?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    let mut hash = Sha256::new();

    hash.update(path.as_os_str().as_encoded_bytes());
    hash.update(metadata.len().to_le_bytes());
    hash.update(modified.as_nanos().to_le_bytes());
    hash.update(size.to_le_bytes());

    let hash: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    let target = cache.join(format!("{hash}.png"));

    if fs
        .symlink_metadata_if_exists(&target)?
        .is_some_and(|meta| meta.is_file())
    {
        return Ok(Thumbnail::Cached(
            tauri_convert_file_src(&target)?.to_string(),
        ));
    }

    let Some(permit) = permit.or_else(|| THUMBNAIL_WORKER.try_acquire().ok())
    else {
        return Ok(Thumbnail::Busy);
    };

    let mut reader = ImageReader::new(BufReader::new(fs.open(&path)?));

    if let Ok(format) = ImageFormat::from_path(&path) {
        reader.set_format(format);
    }

    let image = reader
        .with_guessed_format()?
        .decode()?
        .thumbnail(size, size);

    Ok(Thumbnail::Generated {
        target,
        image,
        permit,
    })
}

fn save_thumbnail(
    fs: &io::WriteIo,
    cache: &Path,
    target: &Path,
    image: DynamicImage,
) -> anyhow::Result<String> {
    fs.create_dir_all(cache)?;

    let mut file = fs.temporary_for(target)?;

    {
        let mut writer = BufWriter::new(&mut file);

        image.write_to(&mut writer, ImageFormat::Png)?;
        writer.flush()?;
    }

    fs.persist(file.into_temp_path(), target, false)?;

    if GENERATED_THUMBNAILS
        .fetch_add(1, Ordering::Relaxed)
        .is_multiple_of(32)
        && let Err(error) = prune_cache(fs, cache, target)
    {
        tracing::warn!(%error, "Could not prune thumbnail cache");
    }

    Ok(tauri_convert_file_src(target)?.to_string())
}

fn prune_cache(
    fs: &io::WriteIo,
    cache: &Path,
    current: &Path,
) -> anyhow::Result<()> {
    let mut entries = Vec::new();
    let mut total = 0;

    for entry in fs.read_dir(cache)? {
        let entry = entry?;
        let metadata = entry.metadata()?;

        if !metadata.is_file() {
            continue;
        }

        total += metadata.len();

        entries.push((
            metadata.modified().unwrap_or(UNIX_EPOCH),
            metadata.len(),
            entry.path(),
        ));
    }

    entries.sort_unstable_by_key(|(modified, _, _)| *modified);

    for (_, size, path) in entries {
        if total <= CACHE_LIMIT {
            break;
        }

        if path != current && fs.remove_file(&path).is_ok() {
            total -= size;
        }
    }

    Ok(())
}
