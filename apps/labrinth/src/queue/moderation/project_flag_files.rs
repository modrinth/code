use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use futures::future::BoxFuture;
use regex::Regex;
use sha2::{Digest, Sha256, Sha512};

use zip::ZipArchive;

use crate::database::ReadOnlyPgPool;
use crate::database::models::copyright_archive_item::{
    CopyrightArchive, CopyrightArchiveMeta,
};
use crate::database::models::ids::{
    DBCopyrightArchiveId, DBFileId, DBProjectId, DBVersionId,
};
use crate::env::{ArchiveScan, ENV};
use crate::file_hosting::{FileHost, FileHostPublicity};
use crate::models::ids::FileId;

use crate::database::models::project_flag_item::PatternName;

use super::project_flag::{
    CopyrightArchiveMatch, CopyrightFileMatch, ScannedFile,
};

const PREFIX_BYTES: usize = 4096;

type ScannedLeaf = (String, String, Vec<PatternName>);

type HashedLeaf = (String, [u8; 64]);

/// A file visited while scanning a project's artifacts, including the
/// artifacts themselves and every archive entry at any depth.
pub(crate) struct HashedFile {
    pub version_id: DBVersionId,
    pub file_id: DBFileId,
    pub file_path: String,
    pub sha512: [u8; 64],
}

pub(crate) struct ProjectFileScan {
    /// Text files, with the patterns found in each.
    pub scanned_files: Vec<ScannedFile>,
    pub hashed_files: Vec<HashedFile>,
    /// Archive entry paths by file ID, relative to the artifact.
    pub archives: BTreeMap<String, Vec<String>>,
}

#[derive(Default)]
struct Budget {
    bytes: u64,
    entries: usize,
}

impl Budget {
    fn consume(&mut self, bytes: u64, config: &ArchiveScan) -> Result<()> {
        (bytes <= config.max_total_bytes - self.bytes).then_some(()).ok_or_else(|| anyhow!("project file scan exceeds total byte budget")).with_context(|| anyhow!("requested {bytes} bytes, remaining {} bytes, maximum {} bytes", config.max_total_bytes - self.bytes, config.max_total_bytes))?;
        self.bytes += bytes;
        Ok(())
    }
}

pub(crate) struct ProjectScanFile {
    pub file_id: DBFileId,
    pub version_id: DBVersionId,
    pub filename: String,
    pub url: String,
    pub size: i64,
}

/// Reports which project file or archive entry is currently being processed.
pub(crate) struct FileScanProgressEvent<'a> {
    pub file_index: usize,
    pub file_total: usize,
    pub path: &'a str,
    pub detail: &'a str,
}

pub(crate) type FileScanProgress = dyn for<'a> Fn(FileScanProgressEvent<'a>) -> BoxFuture<'static, Result<()>>
    + Send
    + Sync;

type ScanProgressState = Arc<Mutex<(String, String)>>;

const PROGRESS_INTERVAL: Duration = Duration::from_secs(30);

fn progress_state(path: &str, detail: &str) -> ScanProgressState {
    Arc::new(Mutex::new((path.to_owned(), detail.to_owned())))
}

async fn report_file_progress(
    progress: Option<&FileScanProgress>,
    file_index: usize,
    file_total: usize,
    path: &str,
    detail: &str,
) -> Result<()> {
    if let Some(progress) = progress {
        progress(FileScanProgressEvent {
            file_index,
            file_total,
            path,
            detail,
        })
        .await?;
    }
    Ok(())
}

async fn with_file_progress<T, F>(
    progress: Option<&FileScanProgress>,
    file_index: usize,
    file_total: usize,
    state: ScanProgressState,
    future: F,
) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    let snapshot = |state: &ScanProgressState| {
        let state = state.lock().unwrap_or_else(|error| error.into_inner());
        (state.0.clone(), state.1.clone())
    };
    let (path, detail) = snapshot(&state);
    report_file_progress(progress, file_index, file_total, &path, &detail)
        .await?;
    tokio::pin!(future);
    let mut ticker = tokio::time::interval(PROGRESS_INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticker.tick().await;
    loop {
        tokio::select! {
            result = &mut future => return result,
            _ = ticker.tick() => {
                let (path, detail) = snapshot(&state);
                report_file_progress(
                    progress,
                    file_index,
                    file_total,
                    &path,
                    &detail,
                )
                .await?;
            }
        }
    }
}

pub(super) async fn load_project_files(
    project_ids: &[DBProjectId],
    ro_pool: &ReadOnlyPgPool,
) -> Result<HashMap<DBProjectId, Vec<ProjectScanFile>>> {
    let mut files = project_ids
        .iter()
        .copied()
        .map(|id| (id, Vec::new()))
        .collect::<HashMap<_, _>>();
    if project_ids.is_empty() {
        return Ok(files);
    }
    let ids = project_ids.iter().map(|id| id.0).collect::<Vec<_>>();
    let rows = sqlx::query!(
        r#"
        SELECT v.mod_id AS project_id, f.id, f.version_id, f.filename, f.url, f.size
        FROM files f
        INNER JOIN versions v ON v.id = f.version_id
        WHERE v.mod_id = ANY($1)
        ORDER BY v.mod_id, v.date_published DESC, v.id DESC, f.id
        "#,
        &ids
    )
    .fetch_all(&**ro_pool)
    .await
    .context("fetching project files for content scanning")?;

    for row in rows {
        files.entry(DBProjectId(row.project_id)).or_default().push(
            ProjectScanFile {
                file_id: DBFileId(row.id),
                version_id: DBVersionId(row.version_id),
                filename: row.filename,
                url: row.url,
                size: i64::from(row.size),
            },
        );
    }
    Ok(files)
}

pub(super) async fn scan_project_files(
    files: &[ProjectScanFile],
    patterns: &BTreeMap<PatternName, Regex>,
    file_host: &dyn FileHost,
    downloads: &Arc<tokio::sync::Semaphore>,
    config: &ArchiveScan,
    progress: Option<&FileScanProgress>,
) -> Result<ProjectFileScan> {
    let mut scanned_files = Vec::new();
    let mut hashed_files = Vec::new();
    let mut archives = BTreeMap::new();
    let mut budget = Budget::default();
    let patterns = Arc::new(patterns.clone());
    let downloads = Arc::clone(downloads);
    for (index, file) in files.iter().enumerate() {
        let file_index = index + 1;
        let file_total = files.len();
        let path = format!("{}/{}", file.version_id.0, file.filename);
        report_file_progress(
            progress,
            file_index,
            file_total,
            &path,
            "checking artifact",
        )
        .await?;
        (file.size >= 0 && file.size as u64 <= config.max_artifact_bytes)
            .then_some(())
            .ok_or_else(|| {
                anyhow!(
                    "file {} exceeds declared artifact size budget",
                    file.file_id.0
                )
            })
            .with_context(|| {
                anyhow!(
                    "declared size {} bytes, maximum {} bytes",
                    file.size,
                    config.max_artifact_bytes
                )
            })?;
        (file.size as u64
                <= config.max_total_bytes - budget.bytes).then_some(()).ok_or_else(|| anyhow!("file {} exceeds remaining declared byte budget",
            file.file_id.0)).with_context(|| anyhow!("declared size {} bytes, remaining {} bytes, maximum {} bytes", file.size, config.max_total_bytes - budget.bytes, config.max_total_bytes))?;
        let cdn_prefix = format!("{}/", ENV.CDN_URL.trim_end_matches('/'));
        let key = file.url.strip_prefix(&cdn_prefix).ok_or_else(|| {
            anyhow!("project file url is outside the configured cdn")
        })?;
        let key = urlencoding::decode(key)
            .context("decoding project file storage key")?;
        ensure!(
            !key.is_empty()
                && !key.contains('\\')
                && key.split('/').all(|part| !matches!(part, "" | "." | "..")),
            "invalid project file storage key"
        );
        let download_sem = Arc::clone(&downloads);
        let permit = with_file_progress(
            progress,
            file_index,
            file_total,
            progress_state(&path, "waiting for download permit"),
            async move {
                download_sem
                    .acquire_owned()
                    .await
                    .context("acquiring project file download permit")
            },
        )
        .await?;
        let data = with_file_progress(
            progress,
            file_index,
            file_total,
            progress_state(&path, "downloading artifact"),
            async {
                file_host
                    .read_file(&key, FileHostPublicity::Public)
                    .await
                    .with_context(|| {
                        format!(
                            "reading project file {} from storage",
                            file.file_id.0
                        )
                    })
            },
        )
        .await?;

        (data.len() as u64 <= config.max_artifact_bytes)
            .then_some(())
            .ok_or_else(|| anyhow!("project file exceeds artifact size budget"))
            .with_context(|| {
                anyhow!(
                    "actual size {} bytes, maximum {} bytes",
                    data.len(),
                    config.max_artifact_bytes
                )
            })?;
        budget.consume(data.len() as u64, config)?;
        let archive = is_archive(&data, &path);
        let archive_prefix = format!("{path}!/");
        let patterns = Arc::clone(&patterns);
        let config = config.clone();
        let scan_state = progress_state(&path, "scanning artifact");
        let blocking_scan_state = Arc::clone(&scan_state);
        let (artifact_leaves, artifact_hashes, next_budget) =
            with_file_progress(
                progress,
                file_index,
                file_total,
                scan_state,
                async move {
                    tokio::task::spawn_blocking(move || {
                        let _permit = permit;
                        let mut leaves = Vec::new();
                        let mut hashes = Vec::new();
                        scan_contents(
                            &data,
                            &path,
                            0,
                            &patterns,
                            &mut budget,
                            &mut leaves,
                            &mut hashes,
                            &config,
                            Some(&blocking_scan_state),
                        )?;
                        anyhow::Ok((leaves, hashes, budget))
                    })
                    .await
                    .context("joining project file content scan")?
                },
            )
            .await?;
        budget = next_budget;
        if archive {
            archives.insert(
                FileId::from(file.file_id).to_string(),
                archive_entry_paths(&archive_prefix, &artifact_hashes),
            );
        }
        hashed_files.extend(artifact_hashes.into_iter().map(
            |(file_path, sha512)| HashedFile {
                version_id: file.version_id,
                file_id: file.file_id,
                file_path,
                sha512,
            },
        ));
        scanned_files.extend(artifact_leaves.into_iter().map(
            |(file_path, sha256, found_patterns)| ScannedFile {
                version_id: file.version_id.into(),
                file_id: file.file_id.into(),
                file_path,
                sha256,
                found_patterns,
            },
        ));
    }
    Ok(ProjectFileScan {
        scanned_files,
        hashed_files,
        archives,
    })
}

fn archive_entry_paths(
    archive_prefix: &str,
    hashes: &[HashedLeaf],
) -> Vec<String> {
    let mut entries = hashes
        .iter()
        .filter_map(|(path, _)| {
            path.strip_prefix(archive_prefix).map(str::to_owned)
        })
        .collect::<Vec<_>>();
    entries.sort_unstable();
    entries.dedup();
    entries
}

/// Finds copyright archives containing files with the same SHA-512 digest as
/// any scanned project file, grouped by archive in ID order.
pub(super) async fn match_copyright_archives(
    files: &[HashedFile],
    ro_pool: &ReadOnlyPgPool,
) -> Result<Vec<CopyrightArchiveMatch>> {
    let mut hashes = files
        .iter()
        .map(|file| file.sha512.to_vec())
        .collect::<Vec<_>>();
    hashes.sort_unstable();
    hashes.dedup();
    if hashes.is_empty() {
        return Ok(Vec::new());
    }
    let mut entries = HashMap::<Vec<u8>, Vec<(i64, String)>>::new();
    for row in sqlx::query!(
        r#"
        SELECT archive_id, path, sha512
        FROM copyright_archive_files
        WHERE sha512 = ANY($1)
        "#,
        &hashes,
    )
    .fetch_all(&**ro_pool)
    .await
    .context("fetching copyright archive files matching project files")?
    {
        entries
            .entry(row.sha512)
            .or_default()
            .push((row.archive_id, row.path));
    }
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    for archive_entries in entries.values_mut() {
        archive_entries.sort_unstable();
    }
    let mut archive_ids = entries
        .values()
        .flatten()
        .map(|(archive_id, _)| *archive_id)
        .collect::<Vec<_>>();
    archive_ids.sort_unstable();
    archive_ids.dedup();
    let mut matches = sqlx::query!(
        r#"
        SELECT id AS "id: DBCopyrightArchiveId",
               meta AS "meta: sqlx::types::Json<CopyrightArchiveMeta>"
        FROM copyright_archives
        WHERE id = ANY($1)
        "#,
        &archive_ids,
    )
    .fetch_all(&**ro_pool)
    .await
    .context("fetching copyright archives matching project files")?
    .into_iter()
    .map(|row| {
        (
            row.id.0,
            CopyrightArchiveMatch {
                archive: CopyrightArchive {
                    id: row.id.into(),
                    meta: row.meta.0,
                },
                files: Vec::new(),
            },
        )
    })
    .collect::<BTreeMap<_, _>>();
    for file in files {
        let Some(archive_entries) = entries.get(&file.sha512[..]) else {
            continue;
        };
        for (archive_id, archive_path) in archive_entries {
            if let Some(archive_match) = matches.get_mut(archive_id) {
                archive_match.files.push(CopyrightFileMatch {
                    version_id: file.version_id.into(),
                    file_id: file.file_id.into(),
                    file_path: file.file_path.clone(),
                    archive_path: archive_path.clone(),
                    sha512: hex::encode(file.sha512),
                });
            }
        }
    }
    Ok(matches.into_values().collect())
}

fn is_archive(data: &[u8], path: &str) -> bool {
    data.starts_with(b"PK\x03\x04")
        || data.starts_with(b"PK\x05\x06")
        || data.starts_with(b"PK\x07\x08")
        || path.rsplit('.').next().is_some_and(|extension| {
            ["zip", "jar", "mrpack"]
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

fn is_text_prefix(data: &[u8]) -> bool {
    let text = match std::str::from_utf8(data) {
        Ok(text) => text,
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(&data[..error.valid_up_to()])
                .unwrap_or_default()
        }
        Err(_) => return false,
    };
    !text.chars().any(|character| {
        character == '\0'
            || (character.is_control() && !character.is_whitespace())
    })
}

fn set_scan_progress(
    progress: Option<&ScanProgressState>,
    path: &str,
    detail: &str,
) {
    if let Some(progress) = progress {
        let mut progress =
            progress.lock().unwrap_or_else(|error| error.into_inner());
        progress.0.clear();
        progress.0.push_str(path);
        progress.1.clear();
        progress.1.push_str(detail);
    }
}

fn scan_contents(
    data: &[u8],
    path: &str,
    depth: usize,
    patterns: &BTreeMap<PatternName, Regex>,
    budget: &mut Budget,
    leaves: &mut Vec<ScannedLeaf>,
    hashes: &mut Vec<HashedLeaf>,
    config: &ArchiveScan,
    progress: Option<&ScanProgressState>,
) -> Result<()> {
    let is_zip = is_archive(data, path);
    set_scan_progress(
        progress,
        path,
        if is_zip {
            "scanning archive"
        } else {
            "scanning artifact"
        },
    );
    hashes.push((path.to_owned(), Sha512::digest(data).into()));
    if is_zip {
        (depth < config.max_depth)
            .then_some(())
            .ok_or_else(|| {
                anyhow!("archive nesting depth budget exceeded at {path}")
            })
            .with_context(|| {
                anyhow!(
                    "attempted archive layer {}, maximum {} layers",
                    depth + 1,
                    config.max_depth
                )
            })?;
        let mut archive = ZipArchive::new(Cursor::new(data))
            .with_context(|| format!("opening archive {path}"))?;
        (archive.len() <= config.max_entries - budget.entries).then_some(()).ok_or_else(|| anyhow!("archive entry budget exceeded at {path}")).with_context(|| anyhow!("archive contains {} entries, remaining {} entries, maximum {} entries", archive.len(), config.max_entries - budget.entries, config.max_entries))?;
        budget.entries += archive.len();
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .with_context(|| format!("opening entry {index} in {path}"))?;
            let entry_path = format!(
                "{path}!/{}",
                entry.name().context("decoding archive entry name")?
            );
            if entry.is_dir() {
                continue;
            }
            set_scan_progress(progress, &entry_path, "scanning archive entry");
            let mut contents = Vec::new();
            let mut prefix = [0; PREFIX_BYTES];
            while contents.len() < PREFIX_BYTES {
                let remaining = PREFIX_BYTES - contents.len();
                let count = entry
                    .read(&mut prefix[..remaining])
                    .context("reading archive entry prefix")?;
                if count == 0 {
                    break;
                }
                budget.consume(count as u64, config)?;
                contents.extend_from_slice(&prefix[..count]);
            }
            let archive_entry = is_archive(&contents, &entry_path);
            if !archive_entry && !is_text_prefix(&contents) {
                let mut hasher = Sha512::new();
                hasher.update(&contents);
                loop {
                    let count = entry
                        .read(&mut prefix)
                        .context("reading archive entry contents")?;
                    if count == 0 {
                        break;
                    }
                    budget.consume(count as u64, config)?;
                    hasher.update(&prefix[..count]);
                }
                hashes.push((entry_path, hasher.finalize().into()));
                continue;
            }
            let limit = if archive_entry {
                config.max_artifact_bytes
            } else {
                config.max_text_bytes
            };
            (entry.size() <= limit)
                .then_some(())
                .ok_or_else(|| {
                    anyhow!(
                        "archive entry size budget exceeded at {entry_path}"
                    )
                })
                .with_context(|| {
                    anyhow!(
                        "declared size {} bytes, maximum {limit} bytes",
                        entry.size()
                    )
                })?;
            (entry.size().saturating_sub(contents.len() as u64)
                    <= config.max_total_bytes - budget.bytes).then_some(()).ok_or_else(|| anyhow!("remaining byte budget exceeded at {entry_path}")).with_context(|| anyhow!("requested {} bytes, remaining {} bytes, maximum {} bytes", entry.size().saturating_sub(contents.len() as u64), config.max_total_bytes - budget.bytes, config.max_total_bytes))?;
            loop {
                let count = entry
                    .read(&mut prefix)
                    .context("reading archive entry contents")?;
                if count == 0 {
                    break;
                }
                (contents.len() as u64 + count as u64 <= limit).then_some(()).ok_or_else(|| anyhow!("archive entry size budget exceeded at {entry_path}")).with_context(|| anyhow!("actual size at least {} bytes, maximum {limit} bytes", contents.len() as u64 + count as u64))?;
                budget.consume(count as u64, config)?;
                contents.extend_from_slice(&prefix[..count]);
            }
            scan_contents(
                &contents,
                &entry_path,
                depth + 1,
                patterns,
                budget,
                leaves,
                hashes,
                config,
                progress,
            )?;
        }
    } else if is_text_prefix(&data[..data.len().min(PREFIX_BYTES)]) {
        set_scan_progress(progress, path, "scanning text file");
        (data.len() as u64 <= config.max_text_bytes)
            .then_some(())
            .ok_or_else(|| anyhow!("text size budget exceeded at {path}"))
            .with_context(|| {
                anyhow!(
                    "actual size {} bytes, maximum {} bytes",
                    data.len(),
                    config.max_text_bytes
                )
            })?;
        if let Ok(text) = std::str::from_utf8(data)
            && is_text_prefix(data)
        {
            let found_patterns = patterns
                .iter()
                .filter(|(_, pattern)| pattern.is_match(text))
                .map(|(name, _)| name.clone())
                .collect();
            leaves.push((
                path.to_owned(),
                hex::encode(Sha256::digest(data)),
                found_patterns,
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::archive_entry_paths;

    #[test]
    fn archive_entries_are_relative_to_the_archive() {
        let hashes = vec![
            ("AABB/example.jar".to_owned(), [0; 64]),
            ("AABB/example.jar!/a/b/c.txt".to_owned(), [0; 64]),
            ("AABB/example.jar!/inner.zip".to_owned(), [0; 64]),
            ("AABB/example.jar!/inner.zip!/d.bin".to_owned(), [0; 64]),
        ];
        assert_eq!(
            archive_entry_paths("AABB/example.jar!/", &hashes),
            vec![
                "a/b/c.txt".to_owned(),
                "inner.zip".to_owned(),
                "inner.zip!/d.bin".to_owned(),
            ]
        );
    }
}
