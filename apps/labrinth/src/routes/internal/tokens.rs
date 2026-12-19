use actix_web::{HttpRequest, HttpResponse, delete, web};
use xredis::RedisPool;

use crate::auth::validate::revoke_bearer_token;
use crate::database::PgPool;
use crate::routes::ApiError;
use crate::util::error::Context as _;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(web::scope("/token").service(revoke_self));
}

#[utoipa::path(
	context_path = "/token",
	tag = "personal access tokens",
	operation_id = "revokeSelfToken",
	responses(
		(status = 204, description = "Token revoked"),
		(status = 401, description = "Unauthorized")
	),
	security(("bearer_auth" = []))
)]
#[delete("/self")]
pub async fn revoke_self(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
) -> Result<HttpResponse, ApiError> {
    revoke_bearer_token(&req, &pool, &redis)
        .await
        .auth_context("revoking bearer token")?;

    Ok(HttpResponse::NoContent().finish())
}
