use super::AuthProvider;
use crate::auth::AuthenticationError;
use crate::database::PgPool;
use crate::database::models::{
    DBUser, oauth_token_item::DBOAuthAccessToken,
    pat_item::DBPersonalAccessToken, session_item::DBSession, user_item,
};
use crate::env::ENV;
use crate::models::pats::Scopes;
use crate::models::users::{Role, User};
use crate::queue::session::AuthQueue;
use crate::routes::internal::session::get_session_metadata;
use crate::util::guards::secret_matches;
use actix_web::HttpRequest;
use actix_web::http::header::{AUTHORIZATION, HeaderValue};
use chrono::Utc;
use xredis::RedisPool;

/// An authenticated user, along with the scopes their credentials grant.
///
/// Staff access is decided by [`Scopes::staff`] scopes in `scopes`, never by
/// the user's role.
#[derive(Debug, Clone)]
pub struct UserWithScopes {
    pub user: User,
    pub scopes: Scopes,
}

pub async fn get_maybe_user_from_headers<'a, E>(
    req: &HttpRequest,
    executor: E,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    required_scopes: Scopes,
) -> Result<Option<UserWithScopes>, AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres> + Copy,
{
    if !req.headers().contains_key(AUTHORIZATION) {
        return Ok(None);
    }

    // Fetch DB user record and minos user from headers
    let Some((scopes, db_user)) = get_user_record_from_bearer_token(
        req,
        None,
        executor,
        redis,
        session_queue,
        false,
    )
    .await?
    else {
        return Ok(None);
    };

    if !scopes.contains(required_scopes) {
        return Ok(None);
    }

    Ok(Some(UserWithScopes {
        user: User::from_full(db_user),
        scopes,
    }))
}

pub async fn get_full_user_from_headers<'a, E>(
    req: &HttpRequest,
    executor: E,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    required_scopes: Scopes,
) -> Result<(Scopes, DBUser), AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres> + Copy,
{
    let (scopes, db_user) = get_user_record_from_bearer_token(
        req,
        None,
        executor,
        redis,
        session_queue,
        false,
    )
    .await?
    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

    if !scopes.contains(required_scopes) {
        if db_user.removed_perms().intersects(required_scopes) {
            return Err(AuthenticationError::PermissionRemoved);
        }
        return Err(AuthenticationError::InvalidCredentials);
    }

    Ok((scopes, db_user))
}

#[tracing::instrument(skip(req, executor, redis, session_queue))]
pub async fn get_user_from_headers<'a, E>(
    req: &HttpRequest,
    executor: E,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    required_scopes: Scopes,
) -> Result<UserWithScopes, AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres> + Copy,
{
    let (scopes, db_user) = get_full_user_from_headers(
        req,
        executor,
        redis,
        session_queue,
        required_scopes,
    )
    .await?;

    Ok(UserWithScopes {
        user: User::from_full(db_user),
        scopes,
    })
}

pub async fn get_user_from_bearer_token<'a, E>(
    req: &HttpRequest,
    token: Option<&str>,
    executor: E,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    allow_expired: bool,
) -> Result<UserWithScopes, AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres> + Copy,
{
    let (scopes, db_user) = get_user_record_from_bearer_token(
        req,
        token,
        executor,
        redis,
        session_queue,
        allow_expired,
    )
    .await?
    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

    Ok(UserWithScopes {
        user: User::from_full(db_user),
        scopes,
    })
}

enum BearerToken {
    Session(DBSession),
    PersonalAccessToken(DBPersonalAccessToken),
    OAuthAccessToken(DBOAuthAccessToken),
}

impl BearerToken {
    fn timestamps(&self) -> (chrono::DateTime<Utc>, chrono::DateTime<Utc>) {
        match self {
            Self::Session(token) => (token.created, token.expires),
            Self::PersonalAccessToken(token) => (token.created, token.expires),
            Self::OAuthAccessToken(token) => (token.created, token.expires),
        }
    }
}

/// Resolves a first-party bearer credential without loading its user or recording usage.
async fn resolve_bearer_token<'a, E>(
    token: &str,
    executor: E,
    redis: &RedisPool,
) -> Result<BearerToken, AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>,
{
    let token = match token.split_once('_') {
        Some(("mra", _)) => DBSession::get(token, executor, redis)
            .await?
            .map(BearerToken::Session),
        Some(("mrp", _)) => DBPersonalAccessToken::get(token, executor, redis)
            .await?
            .map(BearerToken::PersonalAccessToken),
        Some(("mro", _)) => DBOAuthAccessToken::get(
            DBOAuthAccessToken::hash_token(token),
            executor,
        )
        .await?
        .map(BearerToken::OAuthAccessToken),
        _ => return Err(AuthenticationError::InvalidAuthMethod),
    };
    token.ok_or(AuthenticationError::InvalidCredentials)
}

pub async fn revoke_bearer_token(
    req: &HttpRequest,
    pool: &PgPool,
    redis: &RedisPool,
) -> Result<(), AuthenticationError> {
    let token =
        resolve_bearer_token(extract_authorization_header(req)?, pool, redis)
            .await?;

    let mut transaction = pool.begin().await?;
    match &token {
        BearerToken::Session(session) => {
            DBSession::remove(session.id, &mut transaction).await?;
        }
        BearerToken::PersonalAccessToken(pat) => {
            DBPersonalAccessToken::remove(pat.id, &mut transaction).await?;
        }
        BearerToken::OAuthAccessToken(access_token) => {
            DBOAuthAccessToken::remove(access_token.id, &mut transaction)
                .await?;
        }
    }
    transaction.commit().await?;

    match token {
        BearerToken::Session(session) => {
            DBSession::clear_cache(
                vec![(
                    Some(session.id),
                    Some(session.session),
                    Some(session.user_id),
                )],
                redis,
            )
            .await?;
        }
        BearerToken::PersonalAccessToken(pat) => {
            DBPersonalAccessToken::clear_cache(
                vec![(Some(pat.id), Some(pat.access_token), Some(pat.user_id))],
                redis,
            )
            .await?;
        }
        BearerToken::OAuthAccessToken(_) => {}
    }

    Ok(())
}

pub async fn get_user_record_from_bearer_token<'a, 'b, E>(
    req: &HttpRequest,
    token: Option<&str>,
    executor: E,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    allow_expired: bool,
) -> Result<Option<(Scopes, user_item::DBUser)>, AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres> + Copy,
{
    let token = if let Some(token) = token {
        token
    } else {
        extract_authorization_header(req)?
    };

    let possible_user =
        if matches!(token.split_once('_'), Some(("github" | "gho" | "ghp", _)))
        {
            let user = AuthProvider::GitHub.get_user(token).await?;
            let id =
                AuthProvider::GitHub.get_user_id(&user.id, executor).await?;

            let user = user_item::DBUser::get_id(
                id.ok_or_else(|| AuthenticationError::InvalidCredentials)?,
                executor,
                redis,
            )
            .await?;

            user.map(|x| {
                (Scopes::all() - Scopes::restricted() - Scopes::staff(), x)
            })
        } else {
            let token = resolve_bearer_token(token, executor, redis).await?;
            if !allow_expired && token.timestamps().1 < Utc::now() {
                return Err(AuthenticationError::InvalidCredentials);
            }
            match token {
                BearerToken::PersonalAccessToken(pat) => {
                    let user =
                        user_item::DBUser::get_id(pat.user_id, executor, redis)
                            .await?;
                    session_queue.add_pat(pat.id).await;
                    user.map(|user| (pat.scopes, user))
                }
                BearerToken::Session(session) => {
                    let user = user_item::DBUser::get_id(
                        session.user_id,
                        executor,
                        redis,
                    )
                    .await?;

                    if req.headers().get("x-ratelimit-key").is_none_or(|x| {
                        !secret_matches(
                            x.as_bytes(),
                            &ENV.RATE_LIMIT_IGNORE_KEY,
                        )
                    }) {
                        let metadata = get_session_metadata(req).await?;
                        session_queue.add_session(session.id, metadata).await;
                    }

                    user.map(|x| (Scopes::all(), x))
                }
                BearerToken::OAuthAccessToken(access_token) => {
                    let user = user_item::DBUser::get_id(
                        access_token.user_id,
                        executor,
                        redis,
                    )
                    .await?;
                    session_queue.add_oauth_access_token(access_token.id).await;
                    user.map(|user| {
                        (access_token.scopes - Scopes::staff(), user)
                    })
                }
            }
        };

    if possible_user
        .as_ref()
        .is_some_and(|(_, user)| user.is_locked())
    {
        return Err(AuthenticationError::AccountLocked);
    }

    Ok(possible_user.map(|(scopes, user)| {
        let allowed_staff =
            Scopes::staff_for_role(&Role::from_string(&user.role));
        let scopes = (scopes - (Scopes::staff() - allowed_staff))
            .with_implied_staff()
            - user.removed_perms();
        (scopes, user)
    }))
}

/// Requires a token issued recently enough to perform a privileged action.
/// This supplements, rather than replaces, authentication and scope checks.
pub async fn require_privileged_token<'a, E>(
    req: &HttpRequest,
    executor: E,
    redis: &RedisPool,
) -> Result<(), AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>,
{
    require_privileged_bearer_token(
        extract_authorization_header(req)?,
        executor,
        redis,
    )
    .await
}

/// Checks the creation time of a bearer token without requiring an HTTP header.
/// Only sessions qualify: a freshly minted PAT or OAuth token does not prove a recent login.
pub async fn require_privileged_bearer_token<'a, E>(
    token: &str,
    executor: E,
    redis: &RedisPool,
) -> Result<(), AuthenticationError>
where
    E: crate::database::Executor<'a, Database = sqlx::Postgres>,
{
    let BearerToken::Session(session) =
        resolve_bearer_token(token, executor, redis).await?
    else {
        return Err(AuthenticationError::InvalidAuthMethod);
    };
    let (created, expires) = (session.created, session.expires);
    let now = Utc::now();
    if expires <= now {
        return Err(AuthenticationError::InvalidCredentials);
    }
    let age = (now - created)
        .to_std()
        .map_err(|_| AuthenticationError::PrivilegedTokenExpired)?;
    if age
        >= std::time::Duration::from_secs(ENV.PRIVILEGED_TOKEN_INVALID_IN_SEC)
    {
        return Err(AuthenticationError::PrivilegedTokenExpired);
    }
    Ok(())
}

pub fn extract_authorization_header(
    req: &HttpRequest,
) -> Result<&str, AuthenticationError> {
    let headers = req.headers();
    let token_val: Option<&HeaderValue> = headers.get(AUTHORIZATION);
    let token_val = token_val
        .ok_or_else(|| AuthenticationError::InvalidAuthMethod)?
        .to_str()
        .map_err(|_| AuthenticationError::InvalidCredentials)?;
    Ok(if let Some(token) = token_val.strip_prefix("Bearer ") {
        token
    } else {
        token_val
    })
}
