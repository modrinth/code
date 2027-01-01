use crate::auth::validate::{
    extract_authorization_header, get_user_from_bearer_token,
};
use crate::auth::{AuthenticationError, get_user_from_headers};
use crate::database::models::DBUserId;
use crate::database::models::payout_restriction_item::DBPayoutRestriction;
use crate::database::models::session_item::DBSession;
use crate::database::models::session_item::SessionBuilder;
use crate::database::models::user_lock_item::DBUserLock;
use crate::database::{PgPool, PgTransaction};
use crate::env::ENV;
use crate::env::StringCsv;
use crate::models::pats::Scopes;
use crate::models::payouts::{PayoutRestrictionMatch, PayoutRestrictionReason};
use crate::models::sessions::Session;
use crate::queue::session::AuthQueue;
use crate::routes::ApiError;
use crate::util::error::Context as _;
use actix_web::http::header::AUTHORIZATION;
use actix_web::web::Data;
use actix_web::{HttpRequest, HttpResponse, delete, get, post, web};
use anyhow::anyhow;
use chrono::{DateTime, Utc};
use rand::distr::Alphanumeric;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha20Rng;
use serde::Serialize;
use woothee::parser::Parser;
use xredis::RedisPool;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(
        web::scope("/session")
            .service(list)
            .service(delete)
            .service(refresh),
    );
}

pub struct SessionMetadata {
    pub city: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub region_code: Option<String>,
    pub locale: Option<String>,
    pub ip: String,

    pub os: Option<String>,
    pub platform: Option<String>,
    pub user_agent: String,
}

pub async fn get_session_metadata(
    req: &HttpRequest,
) -> Result<SessionMetadata, AuthenticationError> {
    let conn_info = req.connection_info().clone();
    let ip_addr = if ENV.CLOUDFLARE_INTEGRATION {
        if let Some(header) = req.headers().get("CF-Connecting-IP") {
            header.to_str().ok()
        } else {
            conn_info.peer_addr()
        }
    } else {
        conn_info.peer_addr()
    };

    let country = req
        .headers()
        .get("cf-ipcountry")
        .and_then(|x| x.to_str().ok());
    let city = req.headers().get("cf-ipcity").and_then(|x| x.to_str().ok());
    let region = req.headers().get("cf-region").and_then(|x| x.to_str().ok());
    let region_code = req
        .headers()
        .get("cf-region-code")
        .and_then(|x| x.to_str().ok());
    let locale = req
        .headers()
        .get("accept-language")
        .and_then(|x| x.to_str().ok())
        .and_then(|x| {
            x.split(',')
                .next()
                .and_then(|x| x.split(';').next())
                .map(str::trim)
                .filter(|x| !x.is_empty())
        });

    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|x| x.to_str().ok())
        .unwrap_or("No user agent");

    let parser = Parser::new();
    let info = parser.parse(user_agent);
    let os = if let Some(info) = info {
        Some((info.os, info.name))
    } else {
        None
    };

    Ok(SessionMetadata {
        os: os.map(|x| x.0.to_string()),
        platform: os.map(|x| x.1.to_string()),
        city: city.map(|x| x.to_string()),
        country: country.map(|x| x.to_string()),
        region: region.map(|x| x.to_string()),
        region_code: region_code.map(|x| x.to_string()),
        locale: locale.map(|x| x.to_string()),
        ip: ip_addr
            .ok_or_else(|| AuthenticationError::InvalidCredentials)?
            .to_string(),
        user_agent: user_agent.to_string(),
    })
}

/// Returns the first payout restriction list (country, ISO 3166-2 region code,
/// or locale) that the login location or locale matches.
fn match_payout_restriction(
    config: &crate::env::Config,
    country: Option<&str>,
    region_code: Option<&str>,
    locale: Option<&str>,
) -> Option<PayoutRestrictionMatch> {
    let listed = |entries: &StringCsv, value: Option<&str>| {
        value.is_some_and(|value| {
            entries
                .iter()
                .any(|entry| entry.eq_ignore_ascii_case(value))
        })
    };

    let restrictions = &config.payout_restrictions;

    if listed(&restrictions.countries, country) {
        return Some(PayoutRestrictionMatch::Country);
    }
    if listed(&restrictions.region_codes, region_code) {
        return Some(PayoutRestrictionMatch::RegionCode);
    }
    if listed(&restrictions.locales, locale) {
        return Some(PayoutRestrictionMatch::Locale);
    }

    None
}

pub async fn issue_session(
    req: HttpRequest,
    user_id: DBUserId,
    transaction: &mut PgTransaction<'_>,
    redis: &RedisPool,
    session_expires: Option<DateTime<Utc>>,
) -> Result<DBSession, AuthenticationError> {
    issue_session_with_created(
        req,
        user_id,
        transaction,
        redis,
        session_expires,
        None,
    )
    .await
}

async fn issue_session_with_created(
    req: HttpRequest,
    user_id: DBUserId,
    transaction: &mut PgTransaction<'_>,
    redis: &RedisPool,
    session_expires: Option<DateTime<Utc>>,
    created: Option<DateTime<Utc>>,
) -> Result<DBSession, AuthenticationError> {
    if DBUserLock::exists(user_id, &mut *transaction).await? {
        return Err(AuthenticationError::AccountLocked);
    }

    let metadata = get_session_metadata(&req).await?;

    let session = ChaCha20Rng::from_rng(&mut rand::rng())
        .sample_iter(&Alphanumeric)
        .take(60)
        .map(char::from)
        .collect::<String>();

    let session = format!("mra_{session}");

    let login_country = metadata.country.clone();
    let login_region_code = metadata
        .country
        .as_ref()
        .zip(metadata.region_code.as_ref())
        .map(|(country, region_code)| format!("{country}-{region_code}"));
    let login_locale = metadata.locale.clone();

    let id = SessionBuilder {
        session,
        user_id,
        os: metadata.os,
        platform: metadata.platform,
        city: metadata.city,
        country: metadata.country,
        region: metadata.region,
        region_code: metadata.region_code,
        locale: metadata.locale,
        ip: metadata.ip,
        user_agent: metadata.user_agent,
        expires: None,
        session_expires,
        created,
    }
    .insert(transaction)
    .await?;

    if let Some(config) = req.app_data::<web::Data<crate::env::Config>>()
        && let Some(matched) = match_payout_restriction(
            config,
            login_country.as_deref(),
            login_region_code.as_deref(),
            login_locale.as_deref(),
        )
    {
        let why = PayoutRestrictionReason::RestrictedCountry {
            session: Some(id.into()),
            matched: Some(matched),
            country: login_country.clone(),
            region_code: login_region_code.clone(),
            locale: login_locale.clone(),
        };
        let applied =
            DBPayoutRestriction::soft_restrict(user_id, why, &mut *transaction)
                .await?;

        if applied {
            tracing::info!(
                user_id = user_id.0,
                country = login_country.as_deref().unwrap_or(""),
                region_code = login_region_code.as_deref().unwrap_or(""),
                locale = login_locale.as_deref().unwrap_or(""),
                "soft-restricted payouts from login location"
            );
        }
    }

    let session = DBSession::get_id(id, &mut *transaction, redis)
        .await?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

    DBSession::clear_cache(
        vec![(
            Some(session.id),
            Some(session.session.clone()),
            Some(session.user_id),
        )],
        redis,
    )
    .await?;

    Ok(session)
}

#[derive(Serialize)]
pub struct AuthSession {
    #[serde(flatten)]
    pub session: Session,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_session: Option<String>,
}

pub async fn issue_auth_sessions(
    req: HttpRequest,
    user_id: DBUserId,
    transaction: &mut PgTransaction<'_>,
    redis: &RedisPool,
    include_app_session: bool,
) -> Result<AuthSession, AuthenticationError> {
    let session =
        issue_session(req.clone(), user_id, transaction, redis, None).await?;
    let app_session = if include_app_session {
        Some(
            issue_session(req, user_id, transaction, redis, None)
                .await?
                .session,
        )
    } else {
        None
    };

    Ok(AuthSession {
        session: Session::from(session, true, None),
        app_session,
    })
}

/// List sessions.
#[utoipa::path(
	context_path = "/session",
	tag = "sessions",
    get,
	operation_id = "listSessions",
	responses(
		(status = 200, description = "List of active sessions", body = serde_json::Value),
		(status = 401, description = "Unauthorized")
	),
    security(("bearer_auth" = ["SESSION_READ"]))
)]
#[get("/list")]
pub async fn list(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let current_user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_READ,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let session = extract_authorization_header(&req)
        .auth_context("authenticating API request")?;

    let session_ids =
        DBSession::get_user_sessions(current_user.id.into(), &**pool, &redis)
            .await
            .internal_context("fetching sessions from database")?;
    let sessions = DBSession::get_many_ids(&session_ids, &**pool, &redis)
        .await
        .internal_context("fetching sessions from database")?
        .into_iter()
        .filter(|x| x.expires > Utc::now())
        .map(|x| Session::from(x, false, Some(session)))
        .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(sessions))
}

/// Delete a session.
#[utoipa::path(
	context_path = "/session",
	tag = "sessions",
    delete,
    operation_id = "deleteSession",
    params(
        ("id" = String, Path, description = "The session ID")
    ),
    responses(
        (status = 204, description = "Session deleted"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = ["SESSION_DELETE"]))
)]
#[delete("/{id}")]
pub async fn delete(
    info: web::Path<(String,)>,
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let current_user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_DELETE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let session = DBSession::get(info.into_inner().0, &**pool, &redis)
        .await
        .internal_context("fetching session from database")?;

    if let Some(session) = session
        && session.user_id == current_user.id.into()
    {
        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;
        DBSession::remove(session.id, &mut transaction)
            .await
            .internal_context("deleting session from database")?;
        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        DBSession::clear_cache(
            vec![(
                Some(session.id),
                Some(session.session),
                Some(session.user_id),
            )],
            &redis,
        )
        .await
        .internal_context("clearing cached data from Redis")?;
    }

    Ok(HttpResponse::NoContent().body(""))
}

/// Refresh a session.
#[utoipa::path(
	context_path = "/session",
	tag = "sessions",
    post,
	operation_id = "refreshSession",
	responses(
		(status = 200, description = "Session refreshed", body = serde_json::Value),
		(status = 401, description = "Unauthorized")
	)
)]
#[post("/refresh")]
pub async fn refresh(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let session = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|x| x.to_str().ok())
        .auth_context_with(|| AuthenticationError::InvalidCredentials)?;

    // We should ensure that the authorization given is a session token, and not some other type of token (like a PAT), since this endpoint is only for refreshing sessions.
    // This is done by checking the prefix of the token, which should be "mra_" for session tokens.
    if !session.starts_with("mra_") {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )));
    }

    let current_user = get_user_from_bearer_token(
        &req,
        Some(session),
        &**pool,
        &redis,
        &session_queue,
        true, // Allow expired sessions, since we want to allow refreshing expired sessions
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let session = DBSession::get(session, &**pool, &redis)
        .await
        .internal_context("fetching session from database")?;

    if let Some(session) = session {
        if current_user.id != session.user_id.into()
            || session.refresh_expires < Utc::now()
        {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;

        DBSession::remove(session.id, &mut transaction)
            .await
            .internal_context("deleting session from database")?
            .ok_or_else(|| AuthenticationError::InvalidCredentials)
            .auth_context("session was already refreshed or revoked")?;
        let new_session = issue_session_with_created(
            req,
            session.user_id,
            &mut transaction,
            &redis,
            Some(session.refresh_expires),
            Some(session.created),
        )
        .await
        .auth_context("authenticating API request")?;
        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        DBSession::clear_cache(
            vec![(
                Some(session.id),
                Some(session.session),
                Some(session.user_id),
            )],
            &redis,
        )
        .await
        .internal_context("clearing cached data from Redis")?;

        Ok(HttpResponse::Ok().json(Session::from(new_session, true, None)))
    } else {
        Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )))
    }
}
