use super::super::icon::is_cached_icon_filename;
use super::client::{get_remote_server_icon, shared_instances_request_error};
use super::*;
use crate::util::io;
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
struct CachedServerIcon {
    filename: String,
    etag: Option<String>,
}

#[tracing::instrument]
pub async fn cache_shared_instance_server_icon(
    instance_id: &str,
) -> crate::Result<Option<String>> {
    let state = State::get().await?;
    shared_instance_server_icon(instance_id, &state).await
}

#[tracing::instrument(skip(state))]
pub(super) async fn shared_instance_server_icon(
    instance_id: &str,
    state: &State,
) -> crate::Result<Option<String>> {
    let credentials =
        ModrinthCredentials::get_and_refresh(&state.pool, &state.api_semaphore)
            .await?
            .ok_or(crate::ErrorKind::NotLoggedIn)?;

    let key = io::sha1_bytes(
        format!("{}:{instance_id}", credentials.user_id).as_bytes(),
    );

    let icons = state.directories.caches_dir().join("icons");
    let mapping = icons.join(format!("shared-server-{key}.json"));
    let file = mapping.clone();
    let cache_dir = icons.clone();

    let cached = io::read_batch(move |fs| -> crate::Result<_> {
        if fs
            .metadata(&file)
            .is_ok_and(|metadata| metadata.len() <= 1024)
            && let Ok(bytes) = fs.read(&file)
            && let Ok(cached) =
                serde_json::from_slice::<CachedServerIcon>(&bytes)
            && is_cached_icon_filename(&cached.filename)
            && fs.exists(&cache_dir.join(&cached.filename))?
        {
            return Ok(Some(cached));
        }

        Ok(None)
    })
    .await?;

    let mut response = get_remote_server_icon(
        instance_id,
        cached.as_ref().and_then(|cached| cached.etag.as_deref()),
        state,
    )
    .await?;

    if response.status() == StatusCode::NOT_FOUND {
        if io::exists(&mapping).await? {
            io::remove_file(&mapping).await?;
        }

        return Ok(None);
    }

    if response.status() == StatusCode::NOT_MODIFIED
        && let Some(cached) = cached
    {
        return Ok(Some(
            io::canonicalize(icons.join(cached.filename))?
                .to_string_lossy()
                .to_string(),
        ));
    }

    if !response.status().is_success() {
        return shared_instances_request_error(
            "get_instance_server_icon",
            Method::GET,
            &format!("/instances/{instance_id}/server-icon"),
            response,
        )
        .await;
    }

    let etag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);

    let mut bytes = Vec::new();

    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
            bail!(crate::ErrorKind::InputError(
                "server icons must be at most 4 MiB".to_string(),
            ));
        }

        bytes.extend_from_slice(&chunk);
    }

    let path: PathBuf =
        crate::api::instance::cache_icon(bytes::Bytes::from(bytes), state)
            .await?;

    let filename = path
        .file_name()
        .ok_or(crate::ErrorKind::InputError(
            "cached server icon has no filename".to_string(),
        ))?
        .to_string_lossy()
        .to_string();

    io::write_atomic(
        &mapping,
        serde_json::to_vec(&CachedServerIcon { filename, etag })?,
    )
    .await?;

    Ok(Some(path.to_string_lossy().to_string()))
}
