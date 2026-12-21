use crate::api::Result;
use crate::api::oauth_utils;
use crate::api::oauth_utils::auth_code_reply::AuthReplySession;
use crate::api::oauth_utils::auth_seal::AuthSeal;
use anyhow::Context;
use std::time::Instant;
use tauri::Manager;
use tauri::Runtime;
use tauri::plugin::TauriPlugin;
use tauri_plugin_opener::OpenerExt;
use theseus::ErrorKind;
use theseus::analytics::{
    self, AppEventType, ModrinthSessionValidationResult,
    ModrinthSignInFailureReason,
};
use theseus::prelude::*;
use url::Url;

const LAUNCHER_AUTH_PROTOCOL: &str = "2";

pub fn init<R: tauri::Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("mr-auth")
        .invoke_handler(tauri::generate_handler![
            modrinth_login,
            logout,
            get,
            get_all,
            set_active,
            remove_account,
            cancel_modrinth_login,
            report_session_validation,
        ])
        .build()
}

#[tauri::command]
pub async fn modrinth_login<R: Runtime>(
    app: tauri::AppHandle<R>,
    flow: mr_auth::ModrinthAuthFlow,
    add_account: Option<bool>,
) -> Result<ModrinthCredentials> {
    let started_at = Instant::now();
    let result = sign_in(&app, flow, add_account.unwrap_or(false)).await;
    let duration_ms = analytics::elapsed_ms(started_at);

    match result {
        Ok(credentials) => {
            analytics::add_event(
                "Generic",
                AppEventType::ModrinthSignIn { duration_ms },
            );
            Ok(credentials)
        }
        Err((reason, error)) => {
            analytics::add_event(
                "Generic",
                AppEventType::ModrinthSignInFailed {
                    reason,
                    duration_ms,
                },
            );
            Err(error.into())
        }
    }
}

async fn sign_in<R: Runtime>(
    app: &tauri::AppHandle<R>,
    flow: mr_auth::ModrinthAuthFlow,
    add_account: bool,
) -> std::result::Result<
    ModrinthCredentials,
    (ModrinthSignInFailureReason, theseus::Error),
> {
    let seal = AuthSeal::generate();
    let mut reply = AuthReplySession::start(seal.nonce().to_string());
    let auth_code_recv_socket = reply.socket_addr().await.map_err(|error| {
        (ModrinthSignInFailureReason::ReplyListenerFailed, error)
    })?;
    let begin_url = mr_auth::authenticate_begin_flow(flow)
        .await
        .map_err(|error| (ModrinthSignInFailureReason::Other, error))?;
    let public_key = seal
        .public_key()
        .map_err(|error| (ModrinthSignInFailureReason::Other, error))?;
    let auth_request_uri = auth_request_url(
        begin_url,
        &auth_code_recv_socket,
        &public_key,
        seal.nonce(),
        add_account,
    )
    .map_err(|error| (ModrinthSignInFailureReason::Other, error))?;

    app.opener()
        .open_url(auth_request_uri, None::<&str>)
        .context("failed to open auth request URI")
        .map_err(|error| {
            (ModrinthSignInFailureReason::BrowserOpenFailed, error)
        })?;

    let auth_code = match reply.wait().await {
        Ok(Some(auth_code)) => auth_code,
        Ok(None) => {
            return Err((
                ModrinthSignInFailureReason::Cancelled,
                ErrorKind::LoginCanceled.into(),
            ));
        }
        Err(error) => {
            return Err((
                ModrinthSignInFailureReason::ReplyListenerFailed,
                error,
            ));
        }
    };
    let session_token = seal
        .open(&auth_code)
        .map_err(|error| (ModrinthSignInFailureReason::InvalidReply, error))?;

    #[rustfmt::skip] // rustfmt makes this look weird
    let credentials = mr_auth::authenticate_finish_flow(&session_token)
        .await
        .map_err(|error| {
            let reason = match theseus::error_code(&error) {
                "network_error" | "api_error" | "parse_error" => {
                    ModrinthSignInFailureReason::FetchUserFailed
                }
                _ => ModrinthSignInFailureReason::Other,
            };
            (reason, error)
        })?;

    if let Some(main_window) = app.get_window("main") {
        main_window.set_focus().ok();
    }

    Ok(credentials)
}

#[tauri::command]
pub async fn logout() -> Result<()> {
    Ok(theseus::mr_auth::logout().await?)
}

#[tauri::command]
pub async fn get() -> Result<Option<ModrinthCredentials>> {
    Ok(theseus::mr_auth::get_credentials().await?)
}

#[tauri::command]
pub async fn get_all() -> Result<Vec<ModrinthCredentials>> {
    Ok(theseus::mr_auth::get_all().await?)
}

#[tauri::command]
pub async fn set_active(user_id: String) -> Result<()> {
    Ok(theseus::mr_auth::set_active(&user_id).await?)
}

#[tauri::command]
pub async fn remove_account(
    user_id: String,
    initial_session_validation_failed: Option<bool>,
) -> Result<()> {
    Ok(theseus::mr_auth::remove_user(
        &user_id,
        initial_session_validation_failed.unwrap_or(false),
    )
    .await?)
}

#[tauri::command]
pub fn cancel_modrinth_login() {
    oauth_utils::auth_code_reply::cancel_pending_auth();
}

#[tauri::command]
pub fn report_session_validation(result: ModrinthSessionValidationResult) {
    analytics::add_event(
        "Generic",
        AppEventType::ModrinthSessionValidated { result },
    );
}

fn auth_request_url(
    begin_url: &str,
    socket: &std::net::SocketAddr,
    public_key: &str,
    nonce: &str,
    add_account: bool,
) -> theseus::Result<String> {
    let mut url =
        Url::parse(begin_url).context("failed to build auth request URI")?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("launcher", "true");
        query.append_pair("protocol", LAUNCHER_AUTH_PROTOCOL);
        query.append_pair("key", public_key);
        query.append_pair("nonce", nonce);
        query.append_pair("ipver", if socket.is_ipv4() { "4" } else { "6" });
        query.append_pair("port", &socket.port().to_string());
        if add_account {
            query.append_pair("add_account", "true");
        }
    }

    Ok(url.into())
}
