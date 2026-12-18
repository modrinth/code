use actix_web::{HttpRequest, delete, get, post, put, web};
use anyhow::anyhow;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use validator::Validate;
use xredis::RedisPool;

use crate::auth::get_user_from_headers;
use crate::database::models::project_flag_item::{
    DBProjectFlagRunResult, PersistedProjectFlag, ProjectFlagRuleRef,
    ProjectFlagRunResultFilters, ProjectFlagRunResultSort,
    ProjectFlagRunResults, ProjectFlagRunRuleResult, ProjectRuleParams,
};
use crate::database::models::{
    DBProject, DBProjectFlagRule, DBProjectFlagRunId,
};
use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models::ids::{ProjectFlagRuleId, ProjectFlagRunId, ProjectId};
use crate::models::pats::Scopes;

use crate::queue::moderation::project_flag::{
    FlagContext, ProjectFlagEngine, ProjectFlagEvaluation,
};
use crate::queue::session::AuthQueue;
use crate::routes::ApiError;
use crate::util::error::Context as _;
use crate::util::temporal::TemporalClient;
use crate::util::validate::{validate_name, validation_errors_to_string};
use crate::workflow::project_flag::{ai_scan, apply, run};

use super::run_response::{ProjectFlagRunExport, ProjectFlagRunResponse};
use super::schema_example;

/// Get an example project flag rule context.
#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = FlagContext))
)]
#[get("/rules/schema")]
pub async fn get_rule_schema(
    req: HttpRequest,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<serde_json::Value>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    Ok(web::Json(
        schema_example::generate::<FlagContext>()
            .internal_context("generating project flag context example")?,
    ))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListRules {
    #[serde(default = "default_limit")]
    pub limit: u16,
    #[serde(default)]
    pub offset: u32,
}

fn default_limit() -> u16 {
    100
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    params(ListRules),
    responses((status = OK, body = [ProjectFlagRuleResponse]))
)]
#[get("/rules")]
pub async fn list_rules(
    req: HttpRequest,
    query: web::Query<ListRules>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Vec<ProjectFlagRuleResponse>>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    if query.limit == 0 {
        return Err(ApiError::Request(anyhow!("`limit` must be at least 1")));
    }
    let rules = DBProjectFlagRule::list(
        i64::from(query.limit),
        i64::from(query.offset),
        &ro_pool,
    )
    .await
    .internal_context("listing project flag rules")?;
    let deployed = deployed_rule_definitions(&ro_pool).await?;
    Ok(web::Json(
        rules
            .into_iter()
            .map(|rule| ProjectFlagRuleResponse::new(rule, &deployed))
            .collect(),
    ))
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    params(("id" = ProjectFlagRuleId, Path)),
    responses((status = OK, body = ProjectFlagRuleResponse), (status = NOT_FOUND))
)]
#[get("/rules/{id}")]
pub async fn get_rule(
    req: HttpRequest,
    path: web::Path<ProjectFlagRuleId>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRuleResponse>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    let rule = DBProjectFlagRule::get(path.into_inner().into(), &ro_pool)
        .await
        .internal_context("fetching project flag rule")?
        .not_found_context("project flag rule not found")?;
    let deployed = deployed_rule_definitions(&ro_pool).await?;
    Ok(web::Json(ProjectFlagRuleResponse::new(rule, &deployed)))
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct CreateRule {
    #[validate(
        length(min = 1, max = 1023),
        custom(function = "validate_name")
    )]
    pub name: String,
    #[validate(nested)]
    pub params: ProjectRuleParams,
    /// Whether the rule is included in the next frozen ruleset, i.e. the next
    /// run or deployment. Defaults to `true` on creation; when omitted on
    /// update, the current value is kept.
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    request_body = CreateRule,
    responses((status = OK, body = ProjectFlagRuleResponse))
)]
#[post("/rules")]
pub async fn create_rule(
    req: HttpRequest,
    body: web::Json<CreateRule>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRuleResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    body.validate().map_err(|error| {
        ApiError::Request(anyhow!(validation_errors_to_string(error, None)))
    })?;
    body.params
        .validate_decision_questions()
        .map_err(ApiError::Request)?;

    let rule = DBProjectFlagRule::create(
        &body.name,
        &body.params,
        body.enabled.unwrap_or(true),
        user.user.id.into(),
        &pool,
    )
    .await
    .internal_context("creating project flag rule")?;
    let deployed = deployed_rule_definitions(&pool).await?;
    Ok(web::Json(ProjectFlagRuleResponse::new(rule, &deployed)))
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    params(("id" = ProjectFlagRuleId, Path)),
    request_body = CreateRule,
    responses((status = OK, body = ProjectFlagRuleResponse), (status = NOT_FOUND))
)]
#[put("/rules/{id}")]
pub async fn update_rule(
    req: HttpRequest,
    path: web::Path<ProjectFlagRuleId>,
    body: web::Json<CreateRule>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRuleResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    body.validate().map_err(|error| {
        ApiError::Request(anyhow!(validation_errors_to_string(error, None)))
    })?;
    body.params
        .validate_decision_questions()
        .map_err(ApiError::Request)?;

    let rule = DBProjectFlagRule::update(
        path.into_inner().into(),
        &body.name,
        &body.params,
        body.enabled,
        user.user.id.into(),
        &pool,
    )
    .await
    .internal_context("updating project flag rule")?
    .not_found_context("project flag rule not found")?;
    let deployed = deployed_rule_definitions(&pool).await?;
    Ok(web::Json(ProjectFlagRuleResponse::new(rule, &deployed)))
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    params(("id" = ProjectFlagRuleId, Path)),
    responses((status = NO_CONTENT), (status = NOT_FOUND))
)]
#[delete("/rules/{id}")]
pub async fn delete_rule(
    req: HttpRequest,
    path: web::Path<ProjectFlagRuleId>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<(), ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;

    if !DBProjectFlagRule::delete(path.into_inner().into(), &pool)
        .await
        .internal_context("deleting project flag rule")?
    {
        return Err(ApiError::NotFound(anyhow!("project flag rule not found")));
    }
    Ok(())
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct ListRunResults {
    #[serde(default = "default_results_limit")]
    #[schema(default = 25, minimum = 1, maximum = 200)]
    pub limit: u32,
    #[serde(default)]
    #[schema(default = 0)]
    pub offset: u32,
    #[serde(default)]
    pub sort: ProjectFlagRunResultSort,
    #[serde(flatten)]
    pub filters: ProjectFlagRunResultFilters,
}

fn default_results_limit() -> u32 {
    25
}

/// List completed project evaluations for a project flag run.
#[utoipa::path(
    get,
    path = "/rules/run/{id}/results",
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("id" = ProjectFlagRunId, Path)),
    request_body = ListRunResults,
    responses(
        (status = OK, body = ProjectFlagRunResults),
        (status = BAD_REQUEST),
        (status = UNAUTHORIZED),
        (status = FORBIDDEN),
        (status = NOT_FOUND)
    )
)]
#[actix_web::query("/rules/run/{id}/results")]
pub async fn list_run_results(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    body: web::Json<ListRunResults>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRunResults>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    if body.limit == 0 || body.limit > 200 {
        return Err(ApiError::Request(anyhow!(
            "`limit` must be between 1 and 200"
        )));
    }
    let id = path.into_inner().into();
    let summary = run::summary(&ro_pool, id)
        .await
        .internal_context("fetching project flag run summary")?;
    let mut results = DBProjectFlagRunResult::list(
        id,
        i64::from(body.limit),
        i64::from(body.offset),
        &body.filters,
        &body.sort,
        &ro_pool,
    )
    .await
    .internal_context("listing project flag run results")?;
    if let Some(summary) = summary {
        results.flag_counts = Some(summary.flag_counts);
        results.total_flagged = Some(summary.total_flagged);
        results.total_by_outcome = Some(summary.total_by_outcome);
        results.total_errors = Some(summary.total_errors);
    }
    for result in &mut results.results {
        to_public_rule_ids(
            &mut result.rules,
            &mut result.effective_flags,
            &mut result.error,
        );
    }
    Ok(web::Json(results))
}

/// Rewrites internal rule IDs in rule errors and result keys to public rule IDs.
fn to_public_rule_ids(
    rules: &mut BTreeMap<String, ProjectFlagRunRuleResult>,
    effective_flags: &mut [PersistedProjectFlag],
    error: &mut Option<String>,
) {
    if let Some(message) = error.take() {
        *error = Some(
            message
                .lines()
                .map(|line| {
                    if let Some((id, rest)) = line.split_once(": ")
                        && rules.contains_key(id)
                        && let Ok(id) = id.parse::<u64>()
                    {
                        return format!("{}: {rest}", ProjectFlagRuleId(id));
                    }
                    line.to_owned()
                })
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    let mut flag_rules = BTreeMap::new();
    let mut rule_refs = HashMap::new();
    *rules = std::mem::take(rules)
        .into_iter()
        .map(|(id, mut rule)| {
            let parsed_id = id.parse::<u64>().ok();
            let public_id = parsed_id
                .map(|id| ProjectFlagRuleId(id).to_string())
                .unwrap_or(id);
            if let Some(rule_ref) =
                rule.name.as_ref().zip(parsed_id).map(|(name, id)| {
                    ProjectFlagRuleRef {
                        id: ProjectFlagRuleId(id),
                        name: name.clone(),
                    }
                })
            {
                rule_refs.insert(rule_ref.id, rule_ref.clone());
                for flag in &mut rule.result.flags {
                    flag.rule = Some(rule_ref.clone());
                    flag_rules.insert(flag.key.clone(), rule_ref.clone());
                }
            }
            (public_id, rule)
        })
        .collect();
    for flag in effective_flags {
        if let Some(rule) = &mut flag.flag.rule {
            if let Some(current) = rule_refs.get(&rule.id) {
                *rule = current.clone();
            }
        } else if let Some(rule) = flag_rules.get(&flag.flag.key) {
            flag.flag.rule = Some(rule.clone());
        }
    }
}

// utoipa's route macro cannot represent QUERY, so register its operation explicitly.
impl utoipa_actix_web::OpenApiFactory for list_run_results {
    fn paths(&self) -> utoipa::openapi::path::Paths {
        use utoipa::Path;

        let mut operation = __path_list_run_results::operation();
        operation.tags = Some(vec!["moderation".to_owned()]);
        utoipa::openapi::path::PathsBuilder::new()
            .path(
                __path_list_run_results::path(),
                utoipa::openapi::path::PathItemBuilder::new()
                    .query(Some(operation))
                    .build(),
            )
            .build()
    }

    fn schemas(
        &self,
        schemas: &mut Vec<(
            String,
            utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>,
        )>,
    ) {
        <__path_list_run_results as utoipa::__dev::SchemaReferences>::schemas(
            schemas,
        );
    }
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct ProjectFlagRunActivity {
    pub num_scanning: i64,
    pub num_workers: usize,
}

/// Count unfinished projects and recently polling Temporal activity worker identities.
#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = ProjectFlagRunActivity))
)]
#[get("/rules/run/activity")]
pub async fn get_run_activity(
    req: HttpRequest,
    temporal: web::Data<TemporalClient>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRunActivity>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    let (num_scanning, num_workers) = tokio::try_join!(
        run::num_scanning(&temporal, &ro_pool),
        run::num_workers(&temporal),
    )
    .internal_context("fetching project flag scan activity")?;
    Ok(web::Json(ProjectFlagRunActivity {
        num_scanning,
        num_workers,
    }))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListRuns {
    #[serde(default = "default_limit")]
    pub limit: u16,
    #[serde(default)]
    pub offset: u32,
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    params(ListRuns),
    responses((status = OK, body = [ProjectFlagRunResponse]))
)]
#[get("/rules/run")]
pub async fn list_runs(
    req: HttpRequest,
    query: web::Query<ListRuns>,
    temporal: web::Data<TemporalClient>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Vec<ProjectFlagRunResponse>>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    if query.limit == 0 || query.limit > 200 {
        return Err(ApiError::Request(anyhow!(
            "`limit` must be between 1 and 200"
        )));
    }
    let runs =
        run::list(&ro_pool, usize::from(query.limit), query.offset as usize)
            .await
            .internal_context("listing project flag runs")?;
    Ok(web::Json(
        ProjectFlagRunResponse::from_runs(runs, &temporal, &ro_pool)
            .await
            .internal_context("aggregating project flag run counts")?,
    ))
}

/// Returns null when the run does not exist.
#[utoipa::path(
    context_path = "/moderation/project-flag", tag = "moderation",
    security(("bearer_auth" = [])), params(("id" = ProjectFlagRunId, Path)),
    responses((status = OK, body = Option<ProjectFlagRunResponse>))
)]
#[get("/rules/run/{id}")]
pub async fn get_run(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    temporal: web::Data<TemporalClient>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Option<ProjectFlagRunResponse>>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    let Some(run) = run::describe(&ro_pool, path.into_inner().into())
        .await
        .internal_context("describing project flag run")?
    else {
        return Ok(web::Json(None));
    };
    let response =
        ProjectFlagRunResponse::from_run_with_state(run, &temporal, &ro_pool)
            .await
            .internal_context("aggregating project flag run counts")?;
    Ok(web::Json(Some(response)))
}

/// Download the complete data of a project flag run as a JSON document.
#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("id" = ProjectFlagRunId, Path)),
    responses(
        (status = OK, body = ProjectFlagRunExport),
        (status = UNAUTHORIZED),
        (status = FORBIDDEN),
        (status = NOT_FOUND)
    )
)]
#[get("/rules/run/{id}/json")]
pub async fn get_run_json(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    temporal: web::Data<TemporalClient>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRunExport>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;

    let id = path.into_inner().into();
    let run = run::describe(&ro_pool, id)
        .await
        .internal_context("describing project flag run")?
        .ok_or_else(|| {
            ApiError::NotFound(anyhow!("project flag run not found"))
        })?;
    let summary = run::completed_summary(&run);
    let (response, results) = tokio::join!(
        ProjectFlagRunResponse::from_run_with_state(run, &temporal, &ro_pool),
        DBProjectFlagRunResult::export(id, &ro_pool),
    );
    let response =
        response.internal_context("aggregating project flag run counts")?;
    let mut results =
        results.internal_context("exporting project flag run results")?;
    for result in &mut results {
        to_public_rule_ids(
            &mut result.rules,
            &mut result.effective_flags,
            &mut result.error,
        );
    }
    Ok(web::Json(ProjectFlagRunExport {
        run: response,
        summary,
        results,
    }))
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct StartRun {
    /// Project IDs to scan. If empty or omitted, every project in the review
    /// queue is scanned.
    #[serde(default)]
    #[schema(default = json!([]))]
    pub project_ids: Vec<ProjectId>,
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    request_body = StartRun,
    responses((status = OK, body = ProjectFlagRunResponse))
)]
#[post("/rules/run")]
pub async fn start_run(
    req: HttpRequest,
    body: web::Json<StartRun>,
    temporal: web::Data<TemporalClient>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRunResponse>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;

    let project_ids = if body.project_ids.is_empty() {
        sqlx::query_scalar!(r#"SELECT id FROM mods WHERE in_review"#)
            .fetch_all(&**pool)
            .await
            .internal_context("fetching queued project IDs")?
            .into_iter()
            .map(crate::database::models::DBProjectId)
            .collect()
    } else {
        body.project_ids
            .iter()
            .map(|id| crate::database::models::DBProjectId::from(*id))
            .collect()
    };
    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting project flag run ruleset freeze")?;
    let ruleset_id = crate::database::models::project_flag_item::freeze_project_flag_ruleset(
        crate::database::models::DBUserId::from(user.user.id),
        &mut transaction,
    )
    .await
    .internal_context("freezing project flag run ruleset")?;
    let id = crate::database::models::ids::generate_project_flag_run_id(
        &mut transaction,
    )
    .await
    .internal_context("generating project flag run ID")?;
    transaction
        .commit()
        .await
        .internal_context("committing project flag run ruleset")?;
    run::start(
        &temporal,
        &pool,
        id,
        ruleset_id,
        project_ids,
        user.user.id.into(),
    )
    .await
    .internal_context(format!(
        "starting project flag run {}; check Temporal workflow `{}` before retrying an ambiguous start",
        ProjectFlagRunId::from(id),
        run::workflow_id(id)
    ))?;
    let ro_pool = ReadOnlyPgPool::from((**pool).clone());
    let run = run::describe(&ro_pool, id)
        .await
        .internal_context("describing started project flag run")?
        .not_found_context("started project flag run not found")?;
    let response =
        ProjectFlagRunResponse::from_run_with_state(run, &temporal, &ro_pool)
            .await
            .internal_context("aggregating project flag run counts")?;
    Ok(web::Json(response))
}

/// Delete a run, its results, and its inactive flags, preserving active flags.
#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    security(("bearer_auth" = [])),
    params(("id" = ProjectFlagRunId, Path)),
    responses((status = OK), (status = NOT_FOUND))
)]
#[delete("/rules/run/{id}")]
pub async fn delete_run(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    temporal: web::Data<TemporalClient>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<(), ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    let id = path.into_inner().into();
    let deleted = run::delete(&temporal, &pool, id)
        .await
        .internal_context("deleting project flag run")?;
    if !deleted {
        return Err(ApiError::NotFound(anyhow!("project flag run not found")));
    }
    Ok(())
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct ProjectFlagDeployment {
    pub ruleset_id: uuid::Uuid,
    pub deployed_by: Option<ariadne::ids::UserId>,
    pub deployed_at: chrono::DateTime<chrono::Utc>,
}

/// The active production revision, or null when automatic rules are disabled.
#[utoipa::path(
    context_path = "/moderation/project-flag", tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = Option<ProjectFlagDeployment>))
)]
#[get("/deployment")]
pub async fn get_deployment(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<Option<ProjectFlagDeployment>>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    let row = sqlx::query!(r#"
        SELECT ruleset_id, deployed_by, deployed_at FROM project_flags_deployed WHERE singleton
    "#).fetch_optional(&**pool).await.internal_context("loading project flag deployment")?;
    Ok(web::Json(row.map(|row| {
        ProjectFlagDeployment {
            ruleset_id: row.ruleset_id,
            deployed_by: row
                .deployed_by
                .map(|id| crate::database::models::DBUserId(id).into()),
            deployed_at: row.deployed_at,
        }
    })))
}

/// Deploys the run's frozen ruleset; does not apply its proposed project review outcomes.
#[utoipa::path(
    context_path = "/moderation/project-flag", tag = "moderation",
    security(("bearer_auth" = [])), params(("id" = ProjectFlagRunId, Path)),
    responses((status = OK, body = ProjectFlagDeployment), (status = BAD_REQUEST), (status = NOT_FOUND))
)]
#[post("/rules/run/{id}/deploy")]
pub async fn deploy_run(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagDeployment>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    let id: DBProjectFlagRunId = path.into_inner().into();
    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting project flag deployment")?;
    let run = sqlx::query!(
        r#"SELECT ruleset_id, completed_at FROM project_flag_runs WHERE id = $1 FOR SHARE"#,
        id.0,
    )
    .fetch_optional(&mut transaction)
    .await
    .internal_context("fetching project flag run for deployment")?
    .not_found_context("project flag run not found")?;
    if run.completed_at.is_none() {
        return Err(ApiError::Request(anyhow!(
            "only completed runs can be deployed"
        )));
    }
    let ruleset_id = run.ruleset_id;
    let user_id = crate::database::models::DBUserId::from(user.user.id);
    let deployment =
        deploy_ruleset(ruleset_id, user_id, &mut transaction).await?;
    transaction
        .commit()
        .await
        .internal_context("committing project flag deployment")?;
    Ok(web::Json(deployment))
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct ProjectFlagRunApply {
    pub ruleset_id: uuid::Uuid,
    pub total_projects: i64,
}

/// Dispatches reconciliation for the run's frozen projects.
///
/// The run's ruleset must already be deployed. Reconciliation schedules review
/// outcomes with their normal delay and does not apply them immediately.
#[utoipa::path(
    context_path = "/moderation/project-flag", tag = "moderation",
    security(("bearer_auth" = [])), params(("id" = ProjectFlagRunId, Path)),
    responses(
        (status = OK, body = ProjectFlagRunApply),
        (status = BAD_REQUEST),
        (status = CONFLICT),
        (status = NOT_FOUND)
    )
)]
#[post("/rules/run/{id}/apply")]
pub async fn apply_run(
    req: HttpRequest,
    path: web::Path<ProjectFlagRunId>,
    temporal: web::Data<TemporalClient>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagRunApply>, ApiError> {
    get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    let id: DBProjectFlagRunId = path.into_inner().into();
    let run = run::describe(&ro_pool, id)
        .await
        .internal_context("fetching project flag run for application")?
        .not_found_context("project flag run not found")?;
    if run.completed_at.is_none() {
        return Err(ApiError::Request(anyhow!(
            "only completed runs can be applied"
        )));
    }
    let deployed = sqlx::query_scalar!(
        r#"SELECT ruleset_id FROM project_flags_deployed WHERE singleton"#
    )
    .fetch_optional(&**pool)
    .await
    .internal_context("loading deployed project flag ruleset")?;
    if deployed != Some(run.ruleset_id) {
        return Err(ApiError::Conflict(anyhow!(
            "project flag run ruleset `{}` is not currently deployed",
            run.ruleset_id
        )));
    }
    apply::start(&temporal, id)
        .await
        .internal_context("starting project flag run apply workflow")?;
    Ok(web::Json(ProjectFlagRunApply {
        ruleset_id: run.ruleset_id,
        total_projects: run.total_projects,
    }))
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct ProjectFlagEvaluationResult {
    pub project_id: ProjectId,
    #[serde(flatten)]
    pub evaluation: ProjectFlagEvaluation,
    pub error: Option<String>,
    /// Why AI answers may be missing from the evaluation, if the AI scan
    /// failed or had not finished by the deadline.
    pub ai_scan_error: Option<String>,
}

/// How long rule evaluation waits for AI scans before evaluating with
/// whatever answers are cached. Unfinished scans keep running in the
/// background.
const EVAL_AI_SCAN_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(45);

/// Maximum number of AI scan workflows awaited concurrently per evaluation.
const EVAL_AI_SCAN_CONCURRENCY: usize = 16;

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct EvalRule {
    #[validate(length(min = 1, max = 100))]
    pub project_ids: Vec<ProjectId>,
    #[validate(nested)]
    pub params: ProjectRuleParams,
    /// Identity attributed to evaluated flags, when testing a saved rule.
    #[serde(default)]
    pub rule: Option<ProjectFlagRuleRef>,
}

#[utoipa::path(
    context_path = "/moderation/project-flag",
    tag = "moderation",
    request_body = EvalRule,
    responses(
        (status = OK, body = Vec<ProjectFlagEvaluationResult>),
        (status = BAD_REQUEST)
    )
)]
#[post("/rule/eval")]
pub async fn eval_rule(
    req: HttpRequest,
    body: web::Json<EvalRule>,
    ro_pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    engine: web::Data<ProjectFlagEngine>,
    temporal: web::Data<TemporalClient>,
) -> Result<web::Json<Vec<ProjectFlagEvaluationResult>>, ApiError> {
    get_user_from_headers(
        &req,
        &***ro_pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_READ,
    )
    .await
    .auth_context("authenticating moderator")?;
    body.validate().map_err(|error| {
        ApiError::Request(anyhow!(validation_errors_to_string(error, None)))
    })?;
    body.params
        .validate_decision_questions()
        .map_err(ApiError::Request)?;
    let EvalRule {
        project_ids,
        params,
        rule,
    } = body.into_inner();
    let engine = engine
        .with_module_snapshot()
        .await
        .internal_context("loading project flag module snapshot")?;
    let compile_engine = engine.clone();
    let call =
        tokio::task::spawn_blocking(move || compile_engine.make_call(&params))
            .await
            .internal_context("joining project flag compilation")?
            .request_context("compiling project flag expression")?;
    let mut seen = HashSet::new();
    let project_ids = project_ids
        .into_iter()
        .filter(|id| seen.insert(*id))
        .collect::<Vec<_>>();
    let questions = call
        .decision_questions
        .values()
        .cloned()
        .collect::<Vec<_>>();
    let deadline = tokio::time::Instant::now() + EVAL_AI_SCAN_TIMEOUT;
    let mut ai_scan_errors = stream::iter(project_ids.iter().copied())
        .map(|project_id| {
            let input = ai_scan::AiScanInput::new(project_id, &questions);
            let temporal = &temporal;
            async move {
                let error = match tokio::time::timeout_at(
                    deadline,
                    ai_scan::scan(temporal, input),
                )
                .await
                {
                    Ok(Ok(())) => None,
                    Ok(Err(error)) => Some(format!("{error:#}")),
                    Err(_) => Some(
                        "AI scan did not finish in time; it continues in the background"
                            .to_owned(),
                    ),
                };
                (project_id, error)
            }
        })
        .buffer_unordered(EVAL_AI_SCAN_CONCURRENCY)
        .collect::<HashMap<_, _>>()
        .await;
    let evaluations = stream::iter(project_ids)
        .map(|project_id| {
            let ai_scan_error = ai_scan_errors.remove(&project_id).flatten();
            let call = &call;
            let engine = &engine;
            let ro_pool = &***ro_pool;
            let redis = &redis;
            let rule = &rule;
            async move {
                let evaluation = async {
                    DBProject::get_id(project_id.into(), ro_pool, redis)
                        .await
                        .internal_context(
                            "fetching project for flag evaluation",
                        )?
                        .not_found_context("project not found")?;
                    engine
                        .scan_flags_with_log(call, project_id.into())
                        .await
                        .request_context("evaluating project flag expression")
                }
                .await;
                match evaluation {
                    Ok(mut evaluation) => {
                        if let Some(rule) = rule {
                            for flag in &mut evaluation.flags {
                                flag.rule = Some(rule.clone());
                            }
                        }
                        ProjectFlagEvaluationResult {
                            project_id,
                            evaluation,
                            error: None,
                            ai_scan_error,
                        }
                    }
                    Err(error) => ProjectFlagEvaluationResult {
                        project_id,
                        evaluation: ProjectFlagEvaluation {
                            flags: Vec::new(),
                            log: Vec::new(),
                        },
                        error: Some(format!("{error:#}")),
                        ai_scan_error,
                    },
                }
            }
        })
        .buffered(4)
        .collect::<Vec<_>>()
        .await;
    Ok(web::Json(evaluations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::internal::moderation::TechReviewFilter;
    use serde_json::json;

    #[test]
    fn run_results_json_defaults_and_flattened_filters() {
        let defaults: ListRunResults =
            serde_json::from_value(json!({})).unwrap();
        assert_eq!(defaults.limit, 25);
        assert_eq!(defaults.offset, 0);
        assert!(matches!(defaults.sort, ProjectFlagRunResultSort::ProjectId));
        assert!(defaults.filters.status.is_none());
        assert!(defaults.filters.rule_id.is_none());
        assert!(defaults.filters.flag_key.is_none());
        assert!(defaults.filters.project_type.is_none());
        assert!(matches!(
            defaults.filters.tech_review,
            TechReviewFilter::Including
        ));

        let rule_id = ProjectFlagRuleId(123);
        let body: ListRunResults = serde_json::from_value(json!({
            "limit": 200,
            "offset": 50,
            "status": "flagged",
            "rule_id": rule_id,
            "flag_key": "test_flag",
            "project_type": "mod",
            "tech_review": "only",
            "sort": "flag_count"
        }))
        .unwrap();
        assert_eq!(body.limit, 200);
        assert_eq!(body.offset, 50);
        assert!(matches!(body.sort, ProjectFlagRunResultSort::FlagCount));
        assert!(body.filters.status.is_some());
        assert_eq!(body.filters.rule_id, Some(rule_id));
        assert_eq!(body.filters.flag_key.as_deref(), Some("test_flag"));
        assert_eq!(body.filters.project_type.as_deref(), Some("mod"));
        assert!(matches!(body.filters.tech_review, TechReviewFilter::Only));
        for body in [
            json!({"limit": -1}),
            json!({"offset": -1}),
            json!({"status": "invalid"}),
            json!({"tech_review": "invalid"}),
            json!({"sort": "invalid"}),
        ] {
            assert!(serde_json::from_value::<ListRunResults>(body).is_err());
        }
    }

    #[test]
    fn run_results_openapi_uses_query_with_json_body() {
        use utoipa_actix_web::OpenApiFactory;

        let paths = serde_json::to_value(list_run_results.paths()).unwrap();
        let path = &paths["/moderation/project-flag/rules/run/{id}/results"];
        assert!(path.get("get").is_none());
        let operation = &path["query"];
        assert!(
            operation["requestBody"]["content"]["application/json"].is_object()
        );
        let parameters = operation["parameters"].as_array().unwrap();
        assert_eq!(parameters.len(), 1);
        assert_eq!(parameters[0]["in"], "path");
        assert_eq!(parameters[0]["name"], "id");
    }

    #[test]
    fn deployment_status_compares_definitions_not_audit_or_other_rules() {
        let rule = DBProjectFlagRule {
            id: crate::database::models::DBProjectFlagRuleId(1),
            name: "test".into(),
            created_by: None,
            created_at: chrono::Utc::now(),
            updated_by: None,
            updated_at: chrono::Utc::now(),
            params: serde_json::from_value(
                serde_json::json!({"expression": "[]"}),
            )
            .unwrap(),
            enabled: true,
        };
        let deployed = HashMap::from([(
            rule.id.0,
            run::RunSnapshot::rule_definition(&rule),
        )]);
        assert_eq!(
            rule_deployment_status(&rule, &HashMap::new()),
            RuleDeploymentStatus::NotDeployed
        );
        let mut current = rule.clone();
        current.updated_at += chrono::Duration::seconds(1);
        current.created_at += chrono::Duration::seconds(1);
        current.updated_by = Some(crate::database::models::DBUserId(42));
        current.created_by = Some(crate::database::models::DBUserId(42));
        assert_eq!(
            rule_deployment_status(&current, &deployed),
            RuleDeploymentStatus::Current
        );
        current.name.push('!');
        assert_eq!(
            rule_deployment_status(&current, &deployed),
            RuleDeploymentStatus::Outdated
        );
        current = rule.clone();
        current.params.expression.push(' ');
        assert_eq!(
            rule_deployment_status(&current, &deployed),
            RuleDeploymentStatus::Outdated
        );
        current = rule.clone();
        current.enabled = false;
        assert_eq!(
            rule_deployment_status(&current, &deployed),
            RuleDeploymentStatus::Outdated
        );
        assert_eq!(
            rule_deployment_status(&current, &HashMap::new()),
            RuleDeploymentStatus::NotDeployed
        );
        current = rule.clone();
        current.id = crate::database::models::DBProjectFlagRuleId(2);
        assert_eq!(
            rule_deployment_status(&current, &deployed),
            RuleDeploymentStatus::NotDeployed
        );
        let response = ProjectFlagRuleResponse::new(rule, &deployed);
        assert_eq!(
            serde_json::to_value(response).unwrap()["deployment_status"],
            "current"
        );
    }

    #[test]
    fn accepts_batch_project_ids() {
        let body: EvalRule = serde_json::from_value(json!({
            "project_ids": ["Abcd", "Efgh"],
            "params": { "expression": "[]" },
        }))
        .unwrap();
        assert!(body.validate().is_ok());
        assert_eq!(body.project_ids.len(), 2);
    }

    #[test]
    fn rejects_empty_and_oversized_batches() {
        for ids in [Vec::<String>::new(), vec!["Abcd".to_owned(); 101]] {
            let body: EvalRule = serde_json::from_value(json!({
                "project_ids": ids,
                "params": { "expression": "[]" },
            }))
            .unwrap();
            assert!(body.validate().is_err());
        }
    }

    #[test]
    fn serializes_per_project_evaluation() {
        let project_id = serde_json::from_value(json!("Abcd")).unwrap();
        let result = ProjectFlagEvaluationResult {
            project_id,
            evaluation: ProjectFlagEvaluation {
                flags: Vec::new(),
                log: vec!["tested".to_owned()],
            },
            error: None,
            ai_scan_error: Some("timed out".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            json!({
                "project_id": "Abcd", "flags": [], "log": ["tested"], "error": null,
                "ai_scan_error": "timed out",
            })
        );
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct ProjectFlagRuleResponse {
    pub id: ProjectFlagRuleId,
    pub name: String,
    pub created_by: Option<crate::database::models::DBUserId>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_by: Option<crate::database::models::DBUserId>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub params: ProjectRuleParams,
    pub enabled: bool,
    pub deployment_status: RuleDeploymentStatus,
}

impl ProjectFlagRuleResponse {
    fn new(
        rule: DBProjectFlagRule,
        deployed: &HashMap<i64, serde_json::Value>,
    ) -> Self {
        let deployment_status = rule_deployment_status(&rule, deployed);
        Self {
            deployment_status,
            id: rule.id.into(),
            name: rule.name,
            created_by: rule.created_by,
            created_at: rule.created_at,
            updated_by: rule.updated_by,
            updated_at: rule.updated_at,
            params: rule.params,
            enabled: rule.enabled,
        }
    }
}

async fn deploy_ruleset(
    ruleset_id: uuid::Uuid,
    user_id: crate::database::models::DBUserId,
    transaction: &mut sqlx_tracing::Transaction<'_, sqlx::Postgres>,
) -> Result<ProjectFlagDeployment, ApiError> {
    let row = sqlx::query!(r#"
        INSERT INTO project_flags_deployed (singleton, ruleset_id, deployed_by, deployed_at)
        VALUES (TRUE, $1, $2, clock_timestamp())
        ON CONFLICT (singleton) DO UPDATE SET ruleset_id = EXCLUDED.ruleset_id,
            deployed_by = EXCLUDED.deployed_by, deployed_at = EXCLUDED.deployed_at
        RETURNING deployed_at
    "#, ruleset_id, user_id.0).fetch_one(&mut *transaction).await
        .internal_context("deploying project flag ruleset")?;
    Ok(ProjectFlagDeployment {
        ruleset_id,
        deployed_by: Some(user_id.into()),
        deployed_at: row.deployed_at,
    })
}

/// Freeze and deploy current staging without starting or applying a run.
#[utoipa::path(
    context_path = "/moderation/project-flag", tag = "moderation",
    security(("bearer_auth" = [])),
    responses((status = OK, body = ProjectFlagDeployment))
)]
#[post("/deployment")]
pub async fn deploy_staging(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<web::Json<ProjectFlagDeployment>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS | Scopes::MODERATION_WRITE,
    )
    .await
    .auth_context("authenticating moderator")?;
    let user_id = crate::database::models::DBUserId::from(user.user.id);
    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting staging deployment")?;
    let ruleset_id = crate::database::models::project_flag_item::freeze_project_flag_ruleset(
        user_id, &mut transaction,
    ).await.internal_context("freezing staging ruleset")?;
    let deployment =
        deploy_ruleset(ruleset_id, user_id, &mut transaction).await?;
    transaction
        .commit()
        .await
        .internal_context("committing staging deployment")?;
    Ok(web::Json(deployment))
}

#[derive(Debug, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuleDeploymentStatus {
    Current,
    Outdated,
    NotDeployed,
}

async fn deployed_rule_definitions(
    pool: &PgPool,
) -> Result<HashMap<i64, serde_json::Value>, ApiError> {
    let row = sqlx::query!(r#"
        SELECT rulesets.rules FROM project_flags_deployed AS deployed
        JOIN project_flag_rulesets AS rulesets ON rulesets.id = deployed.ruleset_id
        WHERE deployed.singleton
    "#)
    .fetch_optional(pool)
    .await
    .internal_context("loading deployed project flag rules")?;
    let rules: Vec<DBProjectFlagRule> = row
        .map(|row| serde_json::from_value(row.rules))
        .transpose()
        .internal_context("decoding deployed project flag rules")?
        .unwrap_or_default();
    Ok(rules
        .iter()
        .map(|rule| (rule.id.0, run::RunSnapshot::rule_definition(rule)))
        .collect())
}

fn rule_deployment_status(
    rule: &DBProjectFlagRule,
    deployed: &HashMap<i64, serde_json::Value>,
) -> RuleDeploymentStatus {
    match deployed.get(&rule.id.0) {
        None => RuleDeploymentStatus::NotDeployed,
        Some(previous)
            if rule.enabled
                && *previous == run::RunSnapshot::rule_definition(rule) =>
        {
            RuleDeploymentStatus::Current
        }
        Some(_) => RuleDeploymentStatus::Outdated,
    }
}
