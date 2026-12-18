use crate::database::ReadOnlyPgPool;
use crate::routes::{
    ApiError, v2_reroute,
    v3::{self, statistics::V3Stats},
};
use crate::util::error::ApiContext as _;
use actix_web::{HttpResponse, get, web};
use xredis::RedisPool;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(get_stats);
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct V2Stats {
    pub projects: Option<i64>,
    pub versions: Option<i64>,
    pub authors: Option<i64>,
    pub files: Option<i64>,
}

/// Get aggregate instance statistics.  
#[utoipa::path(
	tag = "statistics",
    get,
    operation_id = "statistics",
    responses(
        (
            status = 200,
            description = "Expected response to a valid request",
            body = V2Stats
        )
    )
)]
#[get("/statistics")]
pub async fn get_stats(
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
) -> Result<HttpResponse, ApiError> {
    let response = v3::statistics::get_stats(ro_pool, redis)
        .await
        .or_else(v2_reroute::flatten_404_error)
        .api_context("flattening v2 not-found response")?;

    match v2_reroute::extract_ok_json::<V3Stats>(response).await {
        Ok(stats) => {
            let stats = V2Stats {
                projects: stats.projects,
                versions: stats.versions,
                authors: stats.authors,
                files: stats.files,
            };
            Ok(HttpResponse::Ok().json(stats))
        }
        Err(response) => Ok(response),
    }
}
