use actix_web::{HttpRequest, delete, get, post, web};
use anyhow::anyhow;
use serde::Deserialize;
use xredis::RedisPool;

use crate::auth::get_user_from_headers;
use crate::database::PgPool;
use crate::database::models::DBUser;
use crate::database::models::notification_item::NotificationBuilder;
use crate::database::models::payout_restriction_item::DBPayoutRestriction;
use crate::models::notifications::NotificationBody;
use crate::models::pats::Scopes;
use crate::models::payouts::PayoutRestriction;
use crate::queue::session::AuthQueue;
use crate::routes::ApiError;
use crate::util::error::Context as _;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(get_payout_restriction)
        .service(set_payout_restriction)
        .service(delete_payout_restriction);
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct SetPayoutRestrictionRequest {
    pub restriction: PayoutRestriction,
    /// Shown to the user in the email sent when their restriction changes.
    pub reason: String,
}

async fn authenticate_admin(
    req: &HttpRequest,
    pool: &PgPool,
    redis: &RedisPool,
    session_queue: &AuthQueue,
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

    if !user.scopes.contains(Scopes::ADMIN_WRITE) {
        return Err(ApiError::Auth(anyhow!(
            "only admins can manage payout restrictions"
        )));
    }

    Ok(())
}

async fn get_target(
    id: &str,
    pool: &PgPool,
    redis: &RedisPool,
) -> Result<DBUser, ApiError> {
    DBUser::get(id, pool, redis)
        .await
        .internal_context("fetching user from database")?
        .not_found_context("user not found")
}

/// Returns a user's payout restriction.
#[utoipa::path(
	context_path = "/admin/user",
	tag = "moderation",
	responses((status = OK, body = PayoutRestriction), (status = NOT_FOUND))
)]
#[get("/{id}/payout-restriction")]
pub async fn get_payout_restriction(
    req: HttpRequest,
    path: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<PayoutRestriction>, ApiError> {
    authenticate_admin(&req, &pool, &redis, &session_queue).await?;

    let target = get_target(&path.into_inner().0, &pool, &redis).await?;

    let restriction = DBPayoutRestriction::get(target.id, &**pool)
        .await
        .internal_context("fetching payout restriction")?
        .not_found_context("user has no payout restriction")?;

    Ok(web::Json(restriction))
}

/// Sets a user's payout restriction, replacing any existing one.
#[utoipa::path(
	context_path = "/admin/user",
	tag = "moderation",
	request_body = SetPayoutRestrictionRequest,
	responses((status = NO_CONTENT))
)]
#[post("/{id}/payout-restriction")]
pub async fn set_payout_restriction(
    req: HttpRequest,
    path: web::Path<(String,)>,
    body: web::Json<SetPayoutRestrictionRequest>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<(), ApiError> {
    authenticate_admin(&req, &pool, &redis, &session_queue).await?;

    let target = get_target(&path.into_inner().0, &pool, &redis).await?;

    let mut txn = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let previous = DBPayoutRestriction::get(target.id, &mut txn)
        .await
        .internal_context("fetching payout restriction")?;

    DBPayoutRestriction::upsert(target.id, body.restriction, &mut txn)
        .await
        .internal_context("setting payout restriction")?;

    if previous != Some(body.restriction) {
        NotificationBuilder {
            body: NotificationBody::PayoutRestricted {
                restriction: body.restriction,
                reason: body.reason.clone(),
            },
        }
        .insert(target.id, &mut txn, &redis)
        .await
        .internal_context("inserting payout restriction notification")?;
    }

    txn.commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(())
}

/// Removes a user's payout restriction.
#[utoipa::path(
	context_path = "/admin/user",
	tag = "moderation",
	responses((status = NO_CONTENT), (status = NOT_FOUND))
)]
#[delete("/{id}/payout-restriction")]
pub async fn delete_payout_restriction(
    req: HttpRequest,
    path: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<(), ApiError> {
    authenticate_admin(&req, &pool, &redis, &session_queue).await?;

    let target = get_target(&path.into_inner().0, &pool, &redis).await?;

    if !DBPayoutRestriction::delete(target.id, &**pool)
        .await
        .internal_context("removing payout restriction")?
    {
        return Err(ApiError::NotFound(anyhow!(
            "user has no payout restriction"
        )));
    }

    Ok(())
}
