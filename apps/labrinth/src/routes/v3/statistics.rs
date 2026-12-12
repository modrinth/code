use crate::database::ReadOnlyPgPool;
use crate::routes::ApiError;
use crate::util::error::Context as _;
use actix_web::{HttpResponse, get, web};
use xredis::RedisPool;

const STATISTICS_CACHE_NAMESPACE: &str = "statistics:v1";
const STATISTICS_CACHE_TTL_SECONDS: i64 = 10 * 60;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(get_stats_route);
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct V3Stats {
    pub projects: Option<i64>,
    pub versions: Option<i64>,
    pub authors: Option<i64>,
    pub files: Option<i64>,
}

#[utoipa::path(tag = "statistics", responses((status = OK)))]
#[get("/statistics")]
pub async fn get_stats_route(
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
) -> Result<HttpResponse, ApiError> {
    get_stats(ro_pool, redis).await
}

pub async fn get_stats(
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
) -> Result<HttpResponse, ApiError> {
    let mut redis_connection = redis
        .connect()
        .await
        .internal_context("connecting to redis")?;
    let cache_key = redis.key().entity(STATISTICS_CACHE_NAMESPACE, "all");

    if let Some(cached) = redis_connection
        .get_deserialized::<V3Stats>(&cache_key)
        .await
        .internal_context("getting cached statistics")?
    {
        return Ok(HttpResponse::Ok().json(cached));
    }

    let projects = sqlx::query!(
        "
        SELECT COUNT(id)
        FROM mods
        WHERE visibility = 'public' AND review_outcome = 'approved'
        ",
    )
    .fetch_one(&***ro_pool)
    .await
    .internal_context("counting projects")?;

    let versions = sqlx::query!(
        "
        SELECT COUNT(v.id)
        FROM versions v
        INNER JOIN mods m on v.mod_id = m.id AND m.visibility = 'public' AND m.review_outcome = 'approved'
        WHERE v.status = ANY($1)
        ",
        &*crate::models::projects::VersionStatus::iterator()
            .filter(|x| x.is_listed())
            .map(|x| x.to_string())
            .collect::<Vec<String>>(),
    )
    .fetch_one(&***ro_pool)
    .await
    .internal_context("counting versions")?;

    let authors = sqlx::query!(
        "
        SELECT COUNT(DISTINCT u.id)
        FROM users u
        INNER JOIN team_members tm on u.id = tm.user_id AND tm.accepted = TRUE
        INNER JOIN mods m on tm.team_id = m.team_id AND m.visibility = 'public' AND m.review_outcome = 'approved'
        ",
    )
    .fetch_one(&***ro_pool)
    .await
    .internal_context("counting project authors")?;

    let files = sqlx::query!(
        "
        SELECT COUNT(f.id) FROM files f
        INNER JOIN versions v on f.version_id = v.id AND v.status = ANY($1)
        INNER JOIN mods m on v.mod_id = m.id AND m.visibility = 'public' AND m.review_outcome = 'approved'
        ",
        &*crate::models::projects::VersionStatus::iterator()
            .filter(|x| x.is_listed())
            .map(|x| x.to_string())
            .collect::<Vec<String>>(),
    )
    .fetch_one(&***ro_pool)
    .await
    .internal_context("counting version files")?;

    let v3_stats = V3Stats {
        projects: projects.count,
        versions: versions.count,
        authors: authors.count,
        files: files.count,
    };

    redis_connection
        .set_serialized(
            &cache_key,
            &v3_stats,
            Some(STATISTICS_CACHE_TTL_SECONDS),
        )
        .await
        .internal_context("caching statistics")?;

    Ok(HttpResponse::Ok().json(v3_stats))
}
