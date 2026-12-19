use actix_web::{HttpRequest, delete, post, web};
use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use xredis::RedisPool;

use crate::auth::get_user_from_headers;
use crate::database::PgPool;
use crate::database::models::DBUser;
use crate::database::models::pat_item::DBPersonalAccessToken;
use crate::models::ids::PatId;
use crate::models::pats::{PersonalAccessToken, Scopes};
use crate::models::users::User;
use crate::queue::session::AuthQueue;
use crate::routes::ApiError;
use crate::util::error::Context as _;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(lookup_pat).service(revoke_pat);
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct LookupPatRequest {
    pub token: String,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct PatLookup {
    #[schema(value_type = serde_json::Value)]
    pub pat: PersonalAccessToken,
    pub owner: Option<User>,
}

async fn authenticate_admin(
    req: &HttpRequest,
    pool: &PgPool,
    redis: &RedisPool,
    session_queue: &AuthQueue,
    scope: Scopes,
) -> Result<(), ApiError> {
    let user = get_user_from_headers(
        req,
        pool,
        redis,
        session_queue,
        Scopes::SESSION_ACCESS,
    )
    .await
    .auth_context("authenticating API request")?;

    if !user.scopes.contains(scope) {
        return Err(ApiError::Auth(anyhow!(
            "only admins can manage personal access tokens"
        )));
    }

    Ok(())
}

#[utoipa::path(
	context_path = "/admin/pat",
	tag = "moderation",
	request_body = LookupPatRequest,
	responses((status = OK, body = PatLookup), (status = NOT_FOUND))
)]
#[post("/lookup")]
pub async fn lookup_pat(
    req: HttpRequest,
    body: web::Json<LookupPatRequest>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<PatLookup>, ApiError> {
    authenticate_admin(&req, &pool, &redis, &session_queue, Scopes::ADMIN_READ)
        .await?;

    let token = body.into_inner().token;
    let token = token.trim();
    if !token.starts_with("mrp_") {
        return Err(ApiError::Request(anyhow!(
            "token is not a personal access token"
        )));
    }

    let pat = DBPersonalAccessToken::get(token, &**pool, &redis)
        .await
        .internal_context("fetching personal access token from database")?
        .filter(|pat| pat.access_token == token)
        .not_found_context("personal access token not found")?;

    let owner = DBUser::get_id(pat.user_id, &**pool, &redis)
        .await
        .internal_context("fetching user from database")?
        .map(User::from);

    Ok(web::Json(PatLookup {
        pat: PersonalAccessToken::from(pat, false),
        owner,
    }))
}

#[utoipa::path(
	context_path = "/admin/pat",
	tag = "moderation",
	params(("id" = String, Path, description = "The PAT ID")),
	responses((status = NO_CONTENT), (status = NOT_FOUND))
)]
#[delete("/{id}")]
pub async fn revoke_pat(
    req: HttpRequest,
    path: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<(), ApiError> {
    authenticate_admin(
        &req,
        &pool,
        &redis,
        &session_queue,
        Scopes::ADMIN_WRITE,
    )
    .await?;

    let id = path.into_inner().0;
    let pat = DBPersonalAccessToken::get(&id, &**pool, &redis)
        .await
        .internal_context("fetching personal access token from database")?
        .filter(|pat| PatId::from(pat.id).to_string() == id)
        .not_found_context("personal access token not found")?;

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;
    DBPersonalAccessToken::remove(pat.id, &mut transaction)
        .await
        .internal_context("deleting personal access token from database")?;
    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    DBPersonalAccessToken::clear_cache(
        vec![(Some(pat.id), Some(pat.access_token), Some(pat.user_id))],
        &redis,
    )
    .await
    .internal_context("clearing cached data from Redis")?;

    Ok(())
}
