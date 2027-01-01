use std::{num::NonZero, time::Duration};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use temporalio_common::error::ApplicationFailure;
use temporalio_sdk::{
    WorkflowContext, WorkflowResult,
    activities::{ActivityContext, ActivityError},
};
use url::Url;
use xredis::RedisPool;

use super::ProjectFlagActivities;
use super::heartbeat;
use super::model_scan::ModelScanner;
use super::scan_cache::{
    ProjectFlagScanKind, input_hash, load_scan, persist_scan,
};
use crate::database::PgPool;
use crate::database::models::DBProjectId;
use crate::models::v3::ids::ProjectId;

pub(super) async fn scan_project_images<W>(
    ctx: &WorkflowContext<W>,
    project_id: ProjectId,
    maximum_attempts: u32,
) -> WorkflowResult<()> {
    let images = ctx
        .execute_activity(
            ProjectFlagActivities::project_images,
            project_id,
            super::activity_options(
                super::ACTIVITY_TIMEOUT,
                super::ACTIVITY_HEARTBEAT_TIMEOUT,
                maximum_attempts,
            ),
        )
        .await?;

    let results =
        temporalio_sdk::workflows::join_all(images.into_iter().map(|image| {
            ctx.execute_activity(
                ProjectFlagActivities::scan_image,
                image,
                super::activity_options(
                    super::ACTIVITY_TIMEOUT,
                    super::ACTIVITY_HEARTBEAT_TIMEOUT,
                    maximum_attempts,
                ),
            )
        }))
        .await;
    for result in results {
        result?;
    }

    Ok(())
}

#[derive(Debug, thiserror::Error)]
#[error("project inference quota reached")]
pub(super) struct InferenceQuotaReached {
    pub retry_after: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProjectImageSource {
    Icon,
    Gallery { id: i32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageScanInput {
    pub project_id: ProjectId,
    /// Raw image URL used for scanning and scan-cache identity.
    pub url: Url,
    /// Display URL of the processed image, when available.
    #[serde(default)]
    pub image_url: Option<Url>,
    #[serde(default)]
    pub source: Option<ProjectImageSource>,
}

/// Bump when the cached image metadata format or extraction changes.
pub(crate) const IMAGE_METADATA_VERSION: i64 = 1;

/// Shares cache identity between image scanning and cache-only context loading.
pub(crate) fn image_metadata_hash(url: &str) -> blake3::Hash {
    input_hash(url, &[])
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageScanResult {
    pub explicit_probability: Option<f64>,
    pub ai_generated_probability: Option<f64>,
}

/// Increments a fixed-window request counter and checks its quota.
///
/// Returns `None` when allowed or `Some(retry_after)` when over quota. Denied
/// attempts also increment the counter, but do not extend the window. Counter
/// increment, initial expiry, and TTL lookup execute in one Redis transaction.
/// Redis failures return errors rather than allowing requests.
pub async fn check_quota_reached_and_consume(
    redis: &RedisPool,
    namespace: &str,
    key: &str,
    limit: NonZero<u64>,
    window: Duration,
) -> anyhow::Result<Option<Duration>> {
    let mut conn = redis
        .connect()
        .await
        .map_err(|error| anyhow::Error::from_boxed(error.into()))
        .context("connecting to quota Redis")?;
    let key = conn.key().entity(namespace, key);
    let (count, retry_after_ms): (i64, i64) = redis::pipe()
        .atomic()
        .cmd("INCR")
        .arg(&key)
        .cmd("PEXPIRE")
        .arg(&key)
        .arg(window.as_millis())
        .arg("NX")
        .ignore()
        .cmd("PTTL")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .context("checking and consuming quota")?;

    ensure!(count > 0, "invalid quota counter from Redis");
    if count as u64 <= limit.get() {
        Ok(None)
    } else {
        let retry_after_ms = u64::try_from(retry_after_ms)
            .context("invalid quota retry duration from Redis")?;
        Ok(Some(Duration::from_millis(retry_after_ms)))
    }
}

pub(super) fn image_scan_activity_error(error: anyhow::Error) -> ActivityError {
    if let Some(quota) = error.downcast_ref::<InferenceQuotaReached>() {
        let retry_after = quota.retry_after;
        return ActivityError::application(
            ApplicationFailure::builder(error.into_boxed_dyn_error())
                .type_name("InferenceQuotaReached".to_owned())
                .next_retry_delay(retry_after)
                .build(),
        );
    }
    if super::model_scan::is_permanent_scan_error(&error) {
        return ActivityError::application(ApplicationFailure::non_retryable(
            error.into_boxed_dyn_error(),
        ));
    }
    ActivityError::from(error)
}

pub(crate) async fn project_images(
    pool: &PgPool,
    project_id: ProjectId,
) -> Result<Vec<ImageScanInput>> {
    let id = DBProjectId::from(project_id);
    let project = sqlx::query!(
        r#"
        SELECT raw_icon_url, icon_url
        FROM mods
        WHERE id = $1
        "#,
        id.0,
    )
    .fetch_optional(pool)
    .await
    .context("loading project icon for reconciliation")?;
    let Some(project) = project else {
        return Ok(Vec::new());
    };

    let gallery = sqlx::query!(
        r#"
        SELECT id, image_url, raw_image_url
        FROM mods_gallery
        WHERE mod_id = $1
        ORDER BY ordering, id
        "#,
        id.0,
    )
    .fetch_all(pool)
    .await
    .context("loading project gallery for reconciliation")?;

    let mut images = gallery
        .into_iter()
        .map(|image| {
            Ok(ImageScanInput {
                project_id,
                url: Url::parse(&image.raw_image_url)
                    .context("parsing project gallery image URL")?,
                image_url: Url::parse(&image.image_url).ok(),
                source: Some(ProjectImageSource::Gallery { id: image.id }),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let icon_url = project.icon_url;
    if let Some(raw_url) =
        project.raw_icon_url.clone().or_else(|| icon_url.clone())
    {
        let display_url = icon_url.or_else(|| Some(raw_url.clone()));
        images.push(ImageScanInput {
            project_id,
            url: Url::parse(&raw_url).context("parsing project icon URL")?,
            image_url: display_url.and_then(|url| Url::parse(&url).ok()),
            source: Some(ProjectImageSource::Icon),
        });
    }

    Ok(images)
}

pub(super) async fn scan_image(
    scanner: &ModelScanner,
    pool: &PgPool,
    ctx: &ActivityContext,
    input: ImageScanInput,
) -> Result<ImageScanResult> {
    let (explicit_version, ai_generated_version) =
        scanner.image_model_versions()?;
    let project_id = DBProjectId::from(input.project_id);
    let checking = heartbeat::Progress::new(heartbeat::Stage::CheckingCache)
        .with_project(input.project_id)
        .with_file(input.url.as_str())
        .with_detail("checking image scan cache");
    heartbeat::record(ctx, checking.clone()).await?;
    let input_hash = image_input_hash(
        input.url.as_str(),
        ProjectFlagScanKind::Explicit,
        &scanner.config,
    );
    let ai_input_hash = image_input_hash(
        input.url.as_str(),
        ProjectFlagScanKind::AiGenerated,
        &scanner.config,
    );
    let mut cached = ImageScanResult::default();
    for (scan_kind, hash, version, probability) in [
        (
            ProjectFlagScanKind::Explicit,
            input_hash,
            explicit_version,
            &mut cached.explicit_probability,
        ),
        (
            ProjectFlagScanKind::AiGenerated,
            ai_input_hash,
            ai_generated_version,
            &mut cached.ai_generated_probability,
        ),
    ] {
        if let Some(version) = version
            && let Some(result) = heartbeat::keepalive(
                ctx,
                heartbeat::SHORT_HEARTBEAT_INTERVAL,
                || checking.clone(),
                load_scan(
                    pool,
                    scan_kind,
                    project_id,
                    hash.as_bytes(),
                    version,
                ),
            )
            .await?
        {
            *probability = Some(image_scan_probability(&result)?);
        }
    }
    let needs_explicit =
        explicit_version.is_some() && cached.explicit_probability.is_none();
    let needs_ai_generated = ai_generated_version.is_some()
        && cached.ai_generated_probability.is_none();
    let scan_enabled =
        explicit_version.is_some() || ai_generated_version.is_some();
    let metadata_hash = image_metadata_hash(input.url.as_str());
    let cached_metadata = if scan_enabled {
        heartbeat::keepalive(
            ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || checking.clone(),
            load_scan(
                pool,
                ProjectFlagScanKind::ImageMetadata,
                project_id,
                metadata_hash.as_bytes(),
                IMAGE_METADATA_VERSION,
            ),
        )
        .await?
    } else {
        None
    };
    let needs_metadata = scan_enabled && cached_metadata.is_none();
    if !needs_explicit && !needs_ai_generated && !needs_metadata {
        return Ok(cached);
    }

    let reading = heartbeat::Progress::new(heartbeat::Stage::ReadingImage)
        .with_project(input.project_id)
        .with_file(input.url.as_str())
        .with_detail("reading image from storage");
    heartbeat::record(ctx, reading.clone()).await?;
    let (bytes, content_type) = heartbeat::keepalive(
        ctx,
        heartbeat::SHORT_HEARTBEAT_INTERVAL,
        || reading.clone(),
        scanner.read_image(&input),
    )
    .await?;
    if needs_metadata {
        let metadata_progress =
            heartbeat::Progress::new(heartbeat::Stage::ReadingImage)
                .with_project(input.project_id)
                .with_file(input.url.as_str())
                .with_detail("saving image metadata");
        heartbeat::record(ctx, metadata_progress.clone()).await?;
        let (width, height) = read_image_dimensions(&bytes)?;
        heartbeat::keepalive(
            ctx,
            heartbeat::SHORT_HEARTBEAT_INTERVAL,
            || metadata_progress.clone(),
            persist_scan(
                pool,
                ProjectFlagScanKind::ImageMetadata,
                project_id,
                metadata_hash.as_bytes(),
                IMAGE_METADATA_VERSION,
                &serde_json::json!({
                    "width": width.get(),
                    "height": height.get(),
                }),
            ),
        )
        .await?;
    }
    let explicit = async {
        if let Some(version) = explicit_version.filter(|_| needs_explicit) {
            let scanning =
                heartbeat::Progress::new(heartbeat::Stage::ScanningExplicit)
                    .with_project(input.project_id)
                    .with_file(input.url.as_str())
                    .with_detail("scanning explicit image content");
            heartbeat::record(ctx, scanning.clone()).await?;
            let probability = heartbeat::keepalive(
                ctx,
                heartbeat::SHORT_HEARTBEAT_INTERVAL,
                || scanning.clone(),
                scanner.scan_image_explicit(input.project_id, &bytes),
            )
            .await?
            .context("explicit image scanner is disabled")?;
            let persisting =
                heartbeat::Progress::new(heartbeat::Stage::ScanningExplicit)
                    .with_project(input.project_id)
                    .with_file(input.url.as_str())
                    .with_detail("persisting explicit image scan");
            heartbeat::record(ctx, persisting.clone()).await?;
            return heartbeat::keepalive(
                ctx,
                heartbeat::SHORT_HEARTBEAT_INTERVAL,
                || persisting.clone(),
                persist_image_scan(
                    pool,
                    project_id,
                    input_hash.as_bytes(),
                    ProjectFlagScanKind::Explicit,
                    version,
                    probability,
                ),
            )
            .await
            .map(Some);
        }
        Ok(cached.explicit_probability)
    };
    let ai_generated = async {
        if let Some(version) =
            ai_generated_version.filter(|_| needs_ai_generated)
        {
            let scanning =
                heartbeat::Progress::new(heartbeat::Stage::ScanningAiGenerated)
                    .with_project(input.project_id)
                    .with_file(input.url.as_str())
                    .with_detail("scanning AI-generated image content");
            heartbeat::record(ctx, scanning.clone()).await?;
            let probability = heartbeat::keepalive(
                ctx,
                heartbeat::SHORT_HEARTBEAT_INTERVAL,
                || scanning.clone(),
                scanner.scan_image_ai_generated(
                    input.project_id,
                    &bytes,
                    content_type,
                ),
            )
            .await?
            .context("AI-generated image scanner is disabled")?;
            let persisting =
                heartbeat::Progress::new(heartbeat::Stage::ScanningAiGenerated)
                    .with_project(input.project_id)
                    .with_file(input.url.as_str())
                    .with_detail("persisting AI-generated image scan");
            heartbeat::record(ctx, persisting.clone()).await?;
            return heartbeat::keepalive(
                ctx,
                heartbeat::SHORT_HEARTBEAT_INTERVAL,
                || persisting.clone(),
                persist_image_scan(
                    pool,
                    project_id,
                    ai_input_hash.as_bytes(),
                    ProjectFlagScanKind::AiGenerated,
                    version,
                    probability,
                ),
            )
            .await
            .map(Some);
        }
        Ok(cached.ai_generated_probability)
    };
    let (explicit, ai_generated) = tokio::join!(explicit, ai_generated);
    Ok(ImageScanResult {
        explicit_probability: explicit?,
        ai_generated_probability: ai_generated?,
    })
}

pub(crate) fn read_image_dimensions(
    bytes: &[u8],
) -> Result<(NonZero<u32>, NonZero<u32>)> {
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .context("guessing image format")?
        .into_dimensions()
        .context("reading image dimensions")?;
    Ok((
        NonZero::new(width).context("image width must be non-zero")?,
        NonZero::new(height).context("image height must be non-zero")?,
    ))
}

pub(crate) fn image_metadata_dimensions(
    result: &serde_json::Value,
) -> (Option<NonZero<u32>>, Option<NonZero<u32>>) {
    fn dimension(value: &serde_json::Value) -> Option<NonZero<u32>> {
        value
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .and_then(NonZero::new)
    }

    (dimension(&result["width"]), dimension(&result["height"]))
}

pub(crate) fn image_scan_probability(
    result: &serde_json::Value,
) -> Result<f64> {
    let probability = result["probability"]
        .as_f64()
        .context("missing or invalid image scan probability")?;
    ensure!(
        (0.0..=1.0).contains(&probability),
        "image scan probability is out of range"
    );
    Ok(probability)
}

async fn persist_image_scan(
    pool: &PgPool,
    project_id: DBProjectId,
    input_hash: &[u8],
    scan_kind: ProjectFlagScanKind,
    model_version: i64,
    probability: f64,
) -> Result<f64> {
    let result = persist_scan(
        pool,
        scan_kind,
        project_id,
        input_hash,
        model_version,
        &serde_json::json!({ "probability": probability }),
    )
    .await?;
    image_scan_probability(&result)
}

/// Shares cache identity between inference and cache-only rule context loading.
pub(crate) fn image_input_hash(
    url: &str,
    kind: ProjectFlagScanKind,
    config: &crate::env::ProjectFlags,
) -> blake3::Hash {
    let prompt = if kind == ProjectFlagScanKind::Explicit {
        config.infer_explicit_prompt.as_bytes()
    } else {
        &[]
    };
    input_hash(url, prompt)
}

#[cfg(test)]
mod cache_identity_tests {
    use super::*;

    #[test]
    fn explicit_identity_tracks_prompt_and_url() {
        let mut config = crate::env::ProjectFlags::default();
        let original = image_input_hash(
            "https://cdn.example/a.png",
            ProjectFlagScanKind::Explicit,
            &config,
        );
        let ai = image_input_hash(
            "https://cdn.example/a.png",
            ProjectFlagScanKind::AiGenerated,
            &config,
        );
        config.infer_explicit_prompt.push('!');
        assert_ne!(
            original,
            image_input_hash(
                "https://cdn.example/a.png",
                ProjectFlagScanKind::Explicit,
                &config
            )
        );
        assert_ne!(
            original,
            image_input_hash(
                "https://cdn.example/b.png",
                ProjectFlagScanKind::Explicit,
                &config
            )
        );
        assert_eq!(
            ai,
            image_input_hash(
                "https://cdn.example/a.png",
                ProjectFlagScanKind::AiGenerated,
                &config
            )
        );
    }
}
