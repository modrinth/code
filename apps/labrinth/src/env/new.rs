use std::{num::NonZero, time::Duration};

use anyhow::{Context, Result};
use figment::{Figment, providers::Env};
use secrecy::SecretString;
use serde::Deserialize;
use serde_with::{DurationSeconds, serde_as};
use url::Url;

use super::StringCsv;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub project_flags: ProjectFlags,
    /// Restriction lists that soft-restrict payouts for users logging in
    /// from a matching location or locale, unless a stricter restriction
    /// already applies.
    #[serde(default)]
    pub payout_restrictions: PayoutRestrictions,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PayoutRestrictions {
    /// ISO 3166-1 alpha-2 country codes, comma-separated and case-insensitive.
    #[serde(default)]
    pub countries: StringCsv,
    /// Region codes in ISO 3166-2 form (`<country>-<subdivision code>`),
    /// built from the Cloudflare `cf-ipcountry`
    /// and `cf-region-code` headers, comma-separated and case-insensitive.
    #[serde(default)]
    pub region_codes: StringCsv,
    /// Browser locale tags (the preferred `Accept-Language` tag, e.g.
    /// `en-US`), comma-separated and case-insensitive.
    #[serde(default)]
    pub locales: StringCsv,
}

impl Config {
    pub fn load() -> Result<Self> {
        Figment::new()
            .merge(Env::prefixed("MR_").split("__"))
            .extract()
            .context("loading application configuration")
    }
}

#[serde_as]
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ProjectFlags {
    pub archive_scan: ArchiveScan,
    /// Apply scheduled review outcomes (automatic approvals and withholds) once
    /// their deadline passes. Outcomes are still scheduled while disabled.
    pub scheduled_outcome_enabled: bool,
    /// Minimum delay, in seconds, before a scheduled review outcome is applied.
    #[serde_as(as = "DurationSeconds<u64>")]
    pub scheduled_outcome_min_delay: Duration,
    /// Maximum delay, in seconds, before a scheduled review outcome is applied.
    #[serde_as(as = "DurationSeconds<u64>")]
    pub scheduled_outcome_max_delay: Duration,
    /// Start a reconciliation when a project in review is mutated. When
    /// disabled, projects are only reconciled by project flag runs.
    pub reconcile_on_mutation: bool,
    pub infer_decisions: Option<DecisionsConfig>,
    pub infer_explicit_prompt: String,
    pub infer_ai_generated: Option<AiDetectConfig>,
    /// Maximum inference requests per project, per `inference_requests_window`.
    pub inference_requests_limit: NonZero<u64>,
    /// Per-project inference request window, configured in seconds.
    #[serde_as(as = "DurationSeconds<u64>")]
    pub inference_requests_window: Duration,
    /// Maximum total bytes of string data in a single rule script value,
    /// including strings nested in arrays and maps.
    pub script_max_string_bytes: usize,
    /// Maximum operations per rule script evaluation.
    pub script_max_operations: NonZero<u64>,
}

impl Default for ProjectFlags {
    fn default() -> Self {
        Self {
            archive_scan: ArchiveScan::default(),
            scheduled_outcome_enabled: false,
            scheduled_outcome_min_delay: Duration::ZERO,
            scheduled_outcome_max_delay: Duration::ZERO,
            reconcile_on_mutation: false,
            infer_decisions: None,
            infer_explicit_prompt: default_explicit_prompt(),
            infer_ai_generated: None,
            inference_requests_limit: NonZero::new(20).unwrap(),
            inference_requests_window: Duration::from_secs(3600),
            script_max_string_bytes: 16 * 1024 * 1024,
            script_max_operations: NonZero::new(100_000_000).unwrap(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ArchiveScan {
    /// Maximum concurrent artifact downloads and scans per engine, shared by its clones.
    pub download_concurrency: NonZero<usize>,
    /// Maximum buffered artifact size in bytes.
    pub max_artifact_bytes: u64,
    /// Maximum scanned text file size in bytes.
    pub max_text_bytes: u64,
    /// Maximum cumulative downloaded and decompressed bytes per project scan.
    pub max_total_bytes: u64,
    /// Maximum archive entries per project scan, including directories.
    pub max_entries: usize,
    /// Maximum archive nesting layers, including the uploaded archive.
    pub max_depth: usize,
}

impl Default for ArchiveScan {
    fn default() -> Self {
        Self {
            download_concurrency: NonZero::new(8).unwrap(),
            max_artifact_bytes: 512 * 1024 * 1024,
            max_text_bytes: 8 * 1024 * 1024,
            max_total_bytes: 2 * 1024 * 1024 * 1024,
            max_entries: 1_000_000,
            max_depth: 4,
        }
    }
}

fn default_explicit_prompt() -> String {
    "Does this image depict sexually explicit content, \
including explicit sexual activity or exposed genitalia?"
        .to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct DecisionsConfig {
    /// Full Decisions API endpoint, e.g. `https://openrouter.ai/api/alpha/decisions`.
    pub endpoint_url: Url,
    pub api_key: SecretString,
    pub model_name: String,
    /// Increment when the model, prompt, or preprocessing changes.
    #[serde(default = "default_model_version")]
    pub model_version: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AiDetectConfig {
    /// Full Smaug prediction endpoint.
    /// Accepts a POST of raw image bytes with the matching image Content-Type
    /// and returns JSON containing `score`, an AI-generated probability in
    /// [0, 1]. Moderation rules apply their own thresholds, not `flagged`.
    pub endpoint_url: Url,
    /// Optional bearer token for authenticated deployments.
    pub api_key: Option<SecretString>,
    /// Increment when the model or preprocessing changes.
    #[serde(default = "default_model_version")]
    pub model_version: u64,
}

fn default_model_version() -> u64 {
    1
}
