use actix_http::StatusCode;
use actix_web::test;
use common::api_v3::ApiV3;
use common::api_v3::request_data::get_public_project_creation_data;
use common::database::*;
use common::db::reset_project_to_draft;
use common::dummy_data::DUMMY_CATEGORIES;

use crate::common::api_common::models::CommonProject;
use crate::common::api_common::request_data::ProjectCreationRequestData;
use crate::common::api_common::{
    Api, ApiProject, ApiTags, ApiTeams, ApiVersion, AppendsOptionalPat,
};
use crate::common::dummy_data::{
    DummyImage, DummyOrganizationZeta, DummyProjectAlpha, DummyProjectBeta,
    TestFile,
};
use ariadne::ids::base62_impl::parse_base62;
use common::environment::{
    TestEnvironment, with_test_environment, with_test_environment_all,
};
use common::permissions::{PermissionsTest, PermissionsTestContext};
use futures::StreamExt;
use hex::ToHex;
use labrinth::database::models::DBProjectId;
use labrinth::database::models::project_item::{
    PROJECTS_NAMESPACE, PROJECTS_SLUGS_NAMESPACE, ProjectQueryResult,
};
use labrinth::models::ids::ProjectId;
use labrinth::models::pats::Scopes;
use labrinth::models::projects::LegacyProjectStatus;
use labrinth::models::teams::ProjectPermissions;
use labrinth::routes::PROJECT_REDIRECTS_NAMESPACE;
use labrinth::test::pats::create_test_pat;
use labrinth::util::actix::{MultipartSegment, MultipartSegmentData};
use serde_json::json;
use sha1::Digest;
use xredis::RedisValue;

pub mod common;

fn legacy_project_status(
    project: &labrinth::models::projects::Project,
) -> LegacyProjectStatus {
    serde_json::from_value(
        serde_json::to_value(
            labrinth::models::v2::projects::ProjectStatus::from_project(
                project,
            ),
        )
        .unwrap(),
    )
    .unwrap()
}

#[actix_rt::test]
async fn retained_project_flags_block_snapshot_approval_without_double_counting()
 {
    use labrinth::database::models::project_flag_item::{
        DBProjectFlagRunResult, ProjectFlag, ProjectFlagRuleResult,
    };
    use labrinth::models::projects::ReviewOutcome;
    use std::collections::BTreeMap;

    with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
        let project_id = DBProjectId::from(env.dummy.project_alpha.project_id_parsed);
        let what = json!({
            "key": "retained-lifecycle", "reason": "original evidence",
            "retain_when_resolved": true, "flag_outcome": "manual_review",
            "evidence": {"file": "original.jar"},
        });
        let mut transaction = env.db.pool.begin().await.unwrap();
        let id = labrinth::database::models::ids::generate_project_flag_id(&mut transaction).await.unwrap();
        sqlx::query!(
            "INSERT INTO project_flags (id, project_id, what, active) VALUES ($1, $2, $3, TRUE)",
            id.0, project_id.0, what,
        ).execute(&mut transaction).await.unwrap();
        transaction.commit().await.unwrap();
        for (active, emitted, expected_outcome) in [
            (true, false, None),
            (false, false, None),
            (false, true, None),
            (true, true, None),
        ] {
            sqlx::query!("UPDATE project_flags SET active = $1 WHERE id = $2", active, id.0)
                .execute(&*env.db.pool).await.unwrap();
            let mut rules = BTreeMap::new();
            if emitted {
                rules.insert("1".into(), ProjectFlagRuleResult {
                    flags: vec![serde_json::from_value::<ProjectFlag>(what.clone()).unwrap()],
                    log: Vec::new(), error: None,
                });
            }
            DBProjectFlagRunResult::upsert_many(vec![DBProjectFlagRunResult {
                run_id: None, project_id, rules, error: None,
                proposed_review_outcome: if emitted { None } else { Some(ReviewOutcome::Approved) },
            }], &env.db.pool, || false).await.unwrap();
            let stored = sqlx::query!(
                "SELECT num_flags, proposed_review_outcome FROM project_flag_run_results WHERE project_id = $1 ORDER BY evaluated_at DESC, id DESC LIMIT 1",
                project_id.0,
            ).fetch_one(&*env.db.pool).await.unwrap();
            assert_eq!(stored.num_flags, 1);
            assert_eq!(stored.proposed_review_outcome, expected_outcome);
            let stored = sqlx::query!("SELECT what, active FROM project_flags WHERE id = $1", id.0)
                .fetch_one(&*env.db.pool).await.unwrap();
            assert_eq!(stored.what, what);
            assert_eq!(stored.active, active);
            let visible = labrinth::database::models::project_flag_item::DBProjectFlag::get_project_flags(
                project_id, &env.db.ro_pool,
            ).await.unwrap().unwrap();
            let visible = visible.iter().find(|flag| flag.flag.key == "retained-lifecycle").unwrap();
            assert_eq!(visible.active, active);
            assert_eq!(visible.flag.reason.as_deref(), Some("original evidence"));
            assert!(visible.flag.retain_when_resolved);
        }
    }).await;
}

#[actix_rt::test]
async fn project_history_requires_moderation_read() {
    with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
        let project_id = &env.dummy.project_alpha.project_id;
        let moderator_read = create_test_pat(
            Scopes::MODERATION_READ,
            MOD_USER_ID_PARSED,
            &env.db,
        )
        .await;
        let moderator_without_read =
            create_test_pat(Scopes::PROJECT_READ, MOD_USER_ID_PARSED, &env.db)
                .await;
        let owner_read = create_test_pat(
            Scopes::MODERATION_READ,
            USER_USER_ID_PARSED,
            &env.db,
        )
        .await;

        for pat in [
            None,
            USER_USER_PAT,
            Some(owner_read.as_str()),
            Some(moderator_without_read.as_str()),
        ] {
            let response = env
                .api
                .call(
                    test::TestRequest::get()
                        .uri(&format!("/v3/project/{project_id}/history"))
                        .append_pat(pat)
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::UNAUTHORIZED);
        }

        let response = env
            .api
            .call(
                test::TestRequest::get()
                    .uri(&format!("/v3/project/{project_id}/history"))
                    .append_pat(Some(moderator_read.as_str()))
                    .to_request(),
            )
            .await;
        assert_status!(&response, StatusCode::OK);
    })
    .await;
}

#[actix_rt::test]
async fn project_history_records_review_submission_and_cancellation() {
    use labrinth::database::models::DBUserId;
    use labrinth::models::projects::{ProjectDelta, ProjectHistoryEntry};

    with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
        let project_id = &env.dummy.project_alpha.project_id;
        let id = DBProjectId(parse_base62(project_id).unwrap() as i64);
        reset_project_to_draft(
            &env.db,
            env.dummy.project_alpha.project_id_parsed,
        )
        .await
        .unwrap();

        sqlx::query!(
            r#"DELETE FROM project_history WHERE project_id = $1"#,
            id as DBProjectId,
        )
        .execute(&*env.db.pool)
        .await
        .unwrap();

        let mut submitted_history = None;
        for (in_review, expected_count) in [(true, 1), (true, 1), (false, 2)] {
            let response = env
                .api
                .call(
                    test::TestRequest::patch()
                        .uri(&format!("/v3/project/{project_id}"))
                        .append_pat(ADMIN_USER_PAT)
                        .set_json(json!({ "in_review": in_review }))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project = env
                .api
                .get_project_deserialized(project_id, ADMIN_USER_PAT)
                .await;
            assert_eq!(project.in_review, in_review);

            let response = env
                .api
                .call(
                    test::TestRequest::get()
                        .uri(&format!("/v3/project/{project_id}/history"))
                        .append_pat(ADMIN_USER_PAT)
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::OK);
            let history: Vec<ProjectHistoryEntry> =
                test::read_body_json(response).await;
            assert_eq!(history.len(), expected_count);
            assert!(history.iter().all(|entry| {
                entry.project_id == id.into()
                    && entry.done_by
                        == Some(DBUserId(ADMIN_USER_ID_PARSED).into())
            }));
            assert!(matches!(
                history[0].delta,
                ProjectDelta::ChangeInReview {
                    from: false,
                    to: true,
                }
            ));
            let submission = serde_json::to_value(&history[..1]).unwrap();
            if let Some(expected) = &submitted_history {
                assert_eq!(&submission, expected);
            } else {
                submitted_history = Some(submission);
            }
            if !in_review {
                let response = env
                    .api
                    .get_thread(
                        &env.dummy.project_alpha.thread_id,
                        ADMIN_USER_PAT,
                    )
                    .await;
                assert_status!(&response, StatusCode::OK);
                let thread: labrinth::models::threads::Thread =
                    test::read_body_json(response).await;
                assert!(thread.messages.iter().any(|message| matches!(
                    message.body,
                    labrinth::models::threads::MessageBody::ReviewWithdrawn {
                        old_status: LegacyProjectStatus::Processing,
                        new_status: LegacyProjectStatus::Draft,
                    }
                )));
                assert!(matches!(
                    history[1].delta,
                    ProjectDelta::ChangeInReview {
                        from: true,
                        to: false,
                    }
                ));
            }
        }
    })
    .await;
}

#[actix_rt::test]
async fn project_history_returns_ordered_events_and_survives_deletion() {
    use labrinth::database::models::{DBProject, DBUserId};
    use labrinth::models::projects::{
        ProjectDelta, ProjectHistoryEntry, ProjectVisibility,
    };

    with_test_environment(None, |env: TestEnvironment<ApiV3>| async move {
        let project_id = &env.dummy.project_alpha.project_id;
        let project_slug = &env.dummy.project_alpha.project_slug;
        let id = DBProjectId(parse_base62(project_id).unwrap() as i64);
        sqlx::query!(
            r#"DELETE FROM project_history WHERE project_id = $1"#,
            id as DBProjectId,
        )
        .execute(&*env.db.pool)
        .await
        .unwrap();
        let moderator_read = create_test_pat(
            Scopes::MODERATION_READ,
            MOD_USER_ID_PARSED,
            &env.db,
        )
        .await;

        for reference in [project_id.as_str(), project_slug.as_str()] {
            let response = env
                .api
                .call(
                    test::TestRequest::get()
                        .uri(&format!("/v3/project/{reference}/history"))
                        .append_pat(Some(moderator_read.as_str()))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::OK);
            let history: Vec<ProjectHistoryEntry> =
                test::read_body_json(response).await;
            assert!(history.is_empty());
        }

        let mut transaction = env.db.pool.begin().await.unwrap();
        DBProject::record_history(
            id,
            Some(DBUserId(USER_USER_ID_PARSED)),
            ProjectDelta::Created,
            &mut transaction,
        )
        .await
        .unwrap();
        DBProject::record_history(
            id,
            None,
            ProjectDelta::ChangeVisibility {
                from: ProjectVisibility::Public,
                to: ProjectVisibility::Unlisted,
            },
            &mut transaction,
        )
        .await
        .unwrap();
        transaction.commit().await.unwrap();

        let mut expected_history = None;
        for reference in [project_id.as_str(), project_slug.as_str()] {
            let response = env
                .api
                .call(
                    test::TestRequest::get()
                        .uri(&format!("/v3/project/{reference}/history"))
                        .append_pat(Some(moderator_read.as_str()))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::OK);
            let history: Vec<ProjectHistoryEntry> =
                test::read_body_json(response).await;
            assert_eq!(history.len(), 2);
            assert!(history.iter().all(|entry| entry.project_id == id.into()));
            assert_eq!(
                history[0].done_by,
                Some(DBUserId(USER_USER_ID_PARSED).into())
            );
            assert!(matches!(history[0].delta, ProjectDelta::Created));
            assert_eq!(history[1].done_by, None);
            assert!(matches!(
                history[1].delta,
                ProjectDelta::ChangeVisibility {
                    from: ProjectVisibility::Public,
                    to: ProjectVisibility::Unlisted,
                }
            ));
            assert_eq!(history[0].occurred_at, history[1].occurred_at);
            assert!(history[0].id < history[1].id);
            let value = serde_json::to_value(&history).unwrap();
            if let Some(expected) = &expected_history {
                assert_eq!(&value, expected);
            } else {
                expected_history = Some(value);
            }
        }

        let response = env.api.remove_project(project_id, USER_USER_PAT).await;
        assert_status!(&response, StatusCode::NO_CONTENT);
        let response = env
            .api
            .call(
                test::TestRequest::get()
                    .uri(&format!("/v3/project/{project_id}/history"))
                    .append_pat(Some(moderator_read.as_str()))
                    .to_request(),
            )
            .await;
        assert_status!(&response, StatusCode::OK);
        let history: Vec<ProjectHistoryEntry> =
            test::read_body_json(response).await;
        assert_eq!(history.len(), 3);
        assert_eq!(
            serde_json::to_value(&history[..2]).unwrap(),
            expected_history.unwrap()
        );
        assert!(history.windows(2).all(|entries| {
            (entries[0].occurred_at, entries[0].id)
                < (entries[1].occurred_at, entries[1].id)
        }));
        assert_eq!(history[2].project_id, id.into());
        assert_eq!(
            history[2].done_by,
            Some(DBUserId(USER_USER_ID_PARSED).into())
        );
        assert!(matches!(history[2].delta, ProjectDelta::Deleted));
    })
    .await;
}

#[actix_rt::test]
async fn test_get_project() {
    // Test setup and dummy data
    with_test_environment_all(None, |test_env| async move {
        let DummyProjectAlpha {
            project_id: alpha_project_id,
            project_slug: alpha_project_slug,
            version_id: alpha_version_id,
            ..
        } = &test_env.dummy.project_alpha;
        let DummyProjectBeta {
            project_id: beta_project_id,
            ..
        } = &test_env.dummy.project_beta;

        let api = &test_env.api;

        // Perform request on dummy data
        let resp = api.get_project(alpha_project_id, USER_USER_PAT).await;
        assert_status!(&resp, StatusCode::OK);
        let body: serde_json::Value = test::read_body_json(resp).await;

        assert_eq!(body["id"], json!(alpha_project_id));
        assert_eq!(body["slug"], json!(alpha_project_slug));
        let versions = body["versions"].as_array().unwrap();
        assert_eq!(versions[0], json!(alpha_version_id));

        // Confirm that the request was cached
        let mut redis_pool = test_env.db.redis_pool.connect().await.unwrap();
        let slug_key = redis_pool
            .key()
            .entity(PROJECTS_SLUGS_NAMESPACE, alpha_project_slug);
        assert_eq!(
            redis_pool
                .get(&slug_key)
                .await
                .unwrap()
                .and_then(|x| x.parse::<i64>().ok()),
            Some(parse_base62(alpha_project_id).unwrap() as i64)
        );

        let project_key = redis_pool.key().entity(
            PROJECTS_NAMESPACE,
            parse_base62(alpha_project_id).unwrap(),
        );
        let cached_project: RedisValue<
            ProjectQueryResult,
            DBProjectId,
            String,
        > = redis_pool
            .get_deserialized(&project_key)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            cached_project.value().inner.slug.as_ref(),
            Some(alpha_project_slug)
        );

        // Make the request again, this time it should be cached
        let resp = api.get_project(alpha_project_id, USER_USER_PAT).await;
        assert_status!(&resp, StatusCode::OK);

        let body: serde_json::Value = test::read_body_json(resp).await;
        assert_eq!(body["id"], json!(alpha_project_id));
        assert_eq!(body["slug"], json!(alpha_project_slug));

        // Request should fail on non-existent project
        let resp = api.get_project("nonexistent", USER_USER_PAT).await;
        assert_status!(&resp, StatusCode::NOT_FOUND);

        // Similarly, request should fail on non-authorized user, on a yet-to-be-approved or hidden project, with a 404 (hiding the existence of the project)
        let resp = api.get_project(beta_project_id, ENEMY_USER_PAT).await;
        assert_status!(&resp, StatusCode::NOT_FOUND);
    })
    .await;
}

#[actix_rt::test]
async fn project_redirect_cache_respects_visibility() {
    with_test_environment_all(None, |env| async move {
        let public_id = &env.dummy.project_alpha.project_id;
        let private_id = &env.dummy.project_beta.project_id;
        let public_alias = "redirect-public-alias";
        let private_alias = "redirect-private-alias";
        let mut redis = env.db.redis_pool.connect().await.unwrap();
        for (alias, target) in
            [(public_alias, public_id), (private_alias, private_id)]
        {
            let key = redis.key().entity(PROJECT_REDIRECTS_NAMESPACE, alias);
            redis
                .set_serialized(
                    &key,
                    &Some(parse_base62(target).unwrap() as i64),
                    Some(300),
                )
                .await
                .unwrap();
        }

        for user_id in [
            None,
            Some(ENEMY_USER_ID_PARSED),
            Some(USER_USER_ID_PARSED),
            Some(MOD_USER_ID_PARSED),
            Some(ADMIN_USER_ID_PARSED),
        ] {
            let user = if let Some(user_id) = user_id {
                let user = labrinth::models::users::User::from(
                    labrinth::database::models::DBUser::get_id(
                        labrinth::database::models::DBUserId(user_id),
                        &*env.db.pool,
                        &env.db.redis_pool,
                    )
                    .await
                    .unwrap()
                    .unwrap(),
                );
                let scopes = Scopes::staff_for_role(&user.role);
                Some(labrinth::auth::UserWithScopes { user, scopes })
            } else {
                None
            };
            let mut body_refs = [
                public_alias.to_string(),
                private_alias.to_string(),
                public_id.clone(),
                "missing".to_string(),
                private_alias.to_string(),
            ];
            labrinth::routes::resolve_body_refs(
                body_refs.iter_mut().collect(),
                &user,
                &env.db.pool,
                &env.db.redis_pool,
            )
            .await
            .unwrap();
            let expected_private = match user_id {
                None | Some(ENEMY_USER_ID_PARSED) => private_alias,
                _ => private_id.as_str(),
            };
            assert_eq!(
                body_refs,
                [
                    public_id.as_str(),
                    expected_private,
                    public_id.as_str(),
                    "missing",
                    expected_private,
                ]
            );
        }

        let write_pat = create_test_pat(
            Scopes::PROJECT_WRITE,
            USER_USER_ID_PARSED,
            &env.db,
        )
        .await;
        let response = env
            .api
            .edit_project(private_id, json!({}), Some(&write_pat))
            .await;
        assert_status!(&response, StatusCode::NO_CONTENT);
        let response = env
            .api
            .edit_project(private_alias, json!({}), Some(&write_pat))
            .await;
        assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
        let response = env
            .api
            .edit_project_bulk(&[private_alias], json!({}), Some(&write_pat))
            .await;
        assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
        let response =
            env.api.get_project(private_alias, Some(&write_pat)).await;
        assert_status!(&response, StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key("location"));

        let enemy_write_pat = create_test_pat(
            Scopes::PROJECT_WRITE,
            ENEMY_USER_ID_PARSED,
            &env.db,
        )
        .await;
        let response = env
            .api
            .edit_project(private_alias, json!({}), Some(&enemy_write_pat))
            .await;
        assert_status!(&response, StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key("location"));

        for pat in [USER_USER_PAT, MOD_USER_PAT, ADMIN_USER_PAT] {
            let response = env.api.get_project(private_alias, pat).await;
            assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
            assert!(
                response
                    .headers()
                    .get("location")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .ends_with(private_id)
            );
            assert_eq!(
                response.headers().get("cache-control").unwrap(),
                "private, no-store"
            );
        }

        for pat in [None, ENEMY_USER_PAT, FRIEND_USER_PAT] {
            let response = env.api.get_project(private_alias, pat).await;
            assert_status!(&response, StatusCode::NOT_FOUND);
            assert!(!response.headers().contains_key("location"));
            let response = env.api.get_projects(&[private_alias], pat).await;
            assert_status!(&response, StatusCode::OK);
            assert!(!response.headers().contains_key("location"));
            let projects: Vec<CommonProject> =
                test::read_body_json(response).await;
            assert!(projects.is_empty());
        }

        let response = env.api.get_project(public_alias, None).await;
        assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
        assert!(
            response
                .headers()
                .get("location")
                .unwrap()
                .to_str()
                .unwrap()
                .ends_with(public_id)
        );

        for pat in [None, ENEMY_USER_PAT, USER_USER_PAT] {
            let response = env
                .api
                .get_projects(
                    &[
                        public_alias,
                        private_alias,
                        public_id,
                        "missing",
                        private_alias,
                    ],
                    pat,
                )
                .await;
            assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
            let location = response
                .headers()
                .get("location")
                .unwrap()
                .to_str()
                .unwrap();
            let (_, query) = location.split_once('?').unwrap();
            let ids = url::form_urlencoded::parse(query.as_bytes())
                .find(|(name, _)| name == "ids")
                .unwrap()
                .1;
            let ids: Vec<String> = serde_json::from_str(&ids).unwrap();
            let expected_private = if pat == USER_USER_PAT {
                private_id.as_str()
            } else {
                private_alias
            };
            assert_eq!(
                ids,
                [
                    public_id.as_str(),
                    expected_private,
                    public_id.as_str(),
                    "missing",
                    expected_private
                ]
            );
            assert_eq!(
                response.headers().get("cache-control").unwrap(),
                "private, no-store"
            );
        }
    })
    .await;
}

#[actix_rt::test]
async fn project_slug_edit_invalidates_redirect_cache() {
    with_test_environment_all(None, |env| async move {
        let target_id = &env.dummy.project_beta.project_id;
        let project_id = &env.dummy.project_alpha.project_id;
        let alias = "redirect-claimed-slug";
        let mut redis = env.db.redis_pool.connect().await.unwrap();
        let key = redis.key().entity(PROJECT_REDIRECTS_NAMESPACE, alias);
        redis
            .set_serialized(
                &key,
                &Some(parse_base62(target_id).unwrap() as i64),
                Some(300),
            )
            .await
            .unwrap();

        let response = env.api.get_project(alias, USER_USER_PAT).await;
        assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
        assert!(
            response
                .headers()
                .get("location")
                .unwrap()
                .to_str()
                .unwrap()
                .ends_with(target_id)
        );

        let response = env
            .api
            .edit_project(
                project_id,
                json!({ "slug": alias.to_uppercase() }),
                USER_USER_PAT,
            )
            .await;
        assert_status!(&response, StatusCode::NO_CONTENT);

        let response = env.api.get_project(alias, USER_USER_PAT).await;
        assert_status!(&response, StatusCode::OK);
        assert!(!response.headers().contains_key("location"));
        let project: CommonProject = test::read_body_json(response).await;
        assert_eq!(project.id.to_string(), *project_id);
    })
    .await;
}

#[actix_rt::test]
async fn project_redirect_accepts_literal_and_encoded_plus() {
    with_test_environment_all(None, |env| async move {
        let target_id = &env.dummy.project_alpha.project_id;
        let target = parse_base62(target_id).unwrap();
        let percent_target_id = &env.dummy.project_beta.project_id;
        let percent_target = parse_base62(percent_target_id).unwrap();
        let fixture_sql = format!(
            r#"INSERT INTO project_redirects (slug, target_project_id)
			VALUES ('redirect+alias', {target}), ('redirect%2balias', {percent_target})"#
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture_sql))
            .execute(&env.db.pool)
            .await
            .unwrap();

        for project_ref in [
            "redirect+alias",
            "redirect%2Balias",
            "redirect%2balias",
            "redirect%252Balias",
        ] {
            for suffix in ["", "/check", "/check?test=foo%2Bbar"] {
                let response = env
                    .api
                    .get_project(
                        &format!("{project_ref}{suffix}"),
                        USER_USER_PAT,
                    )
                    .await;
                assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
                let location = response
                    .headers()
                    .get("location")
                    .unwrap()
                    .to_str()
                    .unwrap();
                let expected_target = if project_ref == "redirect%252Balias" {
                    percent_target_id
                } else {
                    target_id
                };
                assert!(
                    location.ends_with(&format!(
                        "/project/{expected_target}{suffix}"
                    ))
                );
            }
        }
    })
    .await;
}

#[actix_rt::test]
async fn project_redirect_cache_preserves_case_sensitive_ids() {
    use labrinth::env::ENV;
    use labrinth::util::actix::AppendsMultipart;

    with_test_environment_all(None, |env| async move {
        let project_id = "CaseTest".to_string();
        let project_id = &project_id;
        let creation_data = get_public_project_creation_data(
            "case-sensitive-project",
            None,
            None,
        );
        let response = env
            .api
            .call(
                test::TestRequest::post()
                    .uri(&format!("/v3/project/{project_id}"))
                    .append_header((
                        "Modrinth-Admin",
                        ENV.LABRINTH_ADMIN_KEY.clone(),
                    ))
                    .append_pat(USER_USER_PAT)
                    .set_multipart(creation_data.segment_data)
                    .to_request(),
            )
            .await;
        assert_status!(&response, StatusCode::OK);

        let target_id = &env.dummy.project_alpha.project_id;
        let alias = project_id.to_lowercase();
        assert_ne!(
            project_id, &alias,
            "fixture ID must contain uppercase letters"
        );
        assert_ne!(project_id, target_id);
        let target = parse_base62(target_id).unwrap();
        let fixture_sql = format!(
            r#"INSERT INTO project_redirects (slug, target_project_id)
			VALUES ('{alias}', {target})"#
        );
        assert!(alias.bytes().all(|byte| byte.is_ascii_alphanumeric()));
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture_sql))
            .execute(&env.db.pool)
            .await
            .unwrap();

        let mut redis = env.db.redis_pool.connect().await.unwrap();
        let keys = [
            redis.key().entity(PROJECT_REDIRECTS_NAMESPACE, project_id),
            redis.key().entity(PROJECT_REDIRECTS_NAMESPACE, &alias),
        ];
        for alias_first in [false, true] {
            redis.delete_many(&keys).await.unwrap();
            let refs = if alias_first {
                [alias.as_str(), project_id.as_str()]
            } else {
                [project_id.as_str(), alias.as_str()]
            };
            for project_ref in refs {
                let response =
                    env.api.get_project(project_ref, USER_USER_PAT).await;
                if project_ref == alias {
                    assert_status!(&response, StatusCode::PERMANENT_REDIRECT);
                    assert!(
                        response
                            .headers()
                            .get("location")
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .ends_with(target_id)
                    );
                } else {
                    assert_status!(&response, StatusCode::OK);
                    assert!(!response.headers().contains_key("location"));
                    let project: CommonProject =
                        test::read_body_json(response).await;
                    assert_eq!(project.id.to_string(), *project_id);
                }
            }

            assert_eq!(
                redis
                    .get_deserialized::<Option<i64>>(&keys[0])
                    .await
                    .unwrap(),
                Some(None)
            );
            assert_eq!(
                redis
                    .get_deserialized::<Option<i64>>(&keys[1])
                    .await
                    .unwrap(),
                Some(Some(target as i64))
            );

            let mut body_refs = [project_id.clone(), alias.clone()];
            labrinth::routes::resolve_body_refs(
                body_refs.iter_mut().collect(),
                &None,
                &env.db.pool,
                &env.db.redis_pool,
            )
            .await
            .unwrap();
            assert_eq!(body_refs, [project_id.clone(), target_id.clone()]);
        }
    })
    .await;
}

#[actix_rt::test]
async fn test_add_remove_project() {
    // Test setup and dummy data
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;

            // Generate test project data.
            let mut json_data = api
                .get_public_project_creation_data_json(
                    "demo",
                    Some(&TestFile::BasicMod),
                )
                .await;

            // Basic json
            let json_segment = MultipartSegment {
                name: "data".to_string(),
                filename: None,
                content_type: Some("application/json".to_string()),
                data: MultipartSegmentData::Text(
                    serde_json::to_string(&json_data).unwrap(),
                ),
            };

            // Basic json, with a different file
            json_data["initial_versions"][0]["file_parts"][0] =
                json!("basic-mod-different.jar");
            let json_diff_file_segment = MultipartSegment {
                data: MultipartSegmentData::Text(
                    serde_json::to_string(&json_data).unwrap(),
                ),
                ..json_segment.clone()
            };

            // Basic json, with a different file, and a different slug
            json_data["slug"] = json!("new_demo");
            json_data["initial_versions"][0]["file_parts"][0] =
                json!("basic-mod-different.jar");
            let json_diff_slug_file_segment = MultipartSegment {
                data: MultipartSegmentData::Text(
                    serde_json::to_string(&json_data).unwrap(),
                ),
                ..json_segment.clone()
            };

            let basic_mod_file = TestFile::BasicMod;
            let basic_mod_different_file = TestFile::BasicModDifferent;

            // Basic file
            let file_segment = MultipartSegment {
                // 'Basic'
                name: basic_mod_file.filename(),
                filename: Some(basic_mod_file.filename()),
                content_type: basic_mod_file.content_type(),
                data: MultipartSegmentData::Binary(basic_mod_file.bytes()),
            };

            // Differently named file, with the SAME content (for hash testing)
            let file_diff_name_segment = MultipartSegment {
                // 'Different'
                name: basic_mod_different_file.filename(),
                filename: Some(basic_mod_different_file.filename()),
                content_type: basic_mod_different_file.content_type(),
                // 'Basic'
                data: MultipartSegmentData::Binary(basic_mod_file.bytes()),
            };

            // Differently named file, with different content
            let file_diff_name_content_segment = MultipartSegment {
                // 'Different'
                name: basic_mod_different_file.filename(),
                filename: Some(basic_mod_different_file.filename()),
                content_type: basic_mod_different_file.content_type(),
                data: MultipartSegmentData::Binary(
                    basic_mod_different_file.bytes(),
                ),
            };

            // Add a project- simple, should work.
            let resp = api
                .create_project(
                    ProjectCreationRequestData {
                        slug: "demo".to_string(),
                        segment_data: vec![
                            json_segment.clone(),
                            file_segment.clone(),
                        ],
                        jar: None, // File not needed at this point
                    },
                    USER_USER_PAT,
                )
                .await;

            assert_status!(&resp, StatusCode::OK);

            // Get the project we just made, and confirm that it's correct
            let project = api
                .get_project_deserialized_common("demo", USER_USER_PAT)
                .await;
            assert!(project.versions.len() == 1);
            let uploaded_version_id = project.versions[0];

            // Checks files to ensure they were uploaded and correctly identify the file
            let hash = sha1::Sha1::digest(basic_mod_file.bytes())
                .encode_hex::<String>();
            let version = api
                .get_version_from_hash_deserialized_common(
                    &hash,
                    "sha1",
                    USER_USER_PAT,
                )
                .await;
            assert_eq!(version.id, uploaded_version_id);

            // Reusing with a different slug and the same file should fail
            // Even if that file is named differently
            let resp = api
                .create_project(
                    ProjectCreationRequestData {
                        slug: "demo".to_string(),
                        segment_data: vec![
                            json_diff_slug_file_segment.clone(),
                            file_diff_name_segment.clone(),
                        ],
                        jar: None, // File not needed at this point
                    },
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::BAD_REQUEST);

            // Reusing with the same slug and a different file should fail
            let resp = api
                .create_project(
                    ProjectCreationRequestData {
                        slug: "demo".to_string(),
                        segment_data: vec![
                            json_diff_file_segment.clone(),
                            file_diff_name_content_segment.clone(),
                        ],
                        jar: None, // File not needed at this point
                    },
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::BAD_REQUEST);

            // Different slug, different file should succeed
            let resp = api
                .create_project(
                    ProjectCreationRequestData {
                        slug: "demo".to_string(),
                        segment_data: vec![
                            json_diff_slug_file_segment.clone(),
                            file_diff_name_content_segment.clone(),
                        ],
                        jar: None, // File not needed at this point
                    },
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::OK);

            // Get
            let project = api
                .get_project_deserialized_common("demo", USER_USER_PAT)
                .await;
            let id = project.id.to_string();

            // Remove the project
            let resp = test_env.api.remove_project("demo", USER_USER_PAT).await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            // Confirm that the project is gone from the cache
            let mut redis_pool =
                test_env.db.redis_pool.connect().await.unwrap();
            let slug_key =
                redis_pool.key().entity(PROJECTS_SLUGS_NAMESPACE, "demo");
            let id_key = redis_pool.key().entity(PROJECTS_SLUGS_NAMESPACE, &id);
            assert_eq!(
                redis_pool
                    .get(&slug_key)
                    .await
                    .unwrap()
                    .and_then(|x| x.parse::<i64>().ok()),
                None
            );
            assert_eq!(
                redis_pool
                    .get(&id_key)
                    .await
                    .unwrap()
                    .and_then(|x| x.parse::<i64>().ok()),
                None
            );

            // Old slug no longer works
            let resp = api.get_project("demo", USER_USER_PAT).await;
            assert_status!(&resp, StatusCode::NOT_FOUND);
        },
    )
    .await;
}

#[actix_rt::test]
pub async fn test_patch_project() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;

            let alpha_project_slug = &test_env.dummy.project_alpha.project_slug;
            let beta_project_slug = &test_env.dummy.project_beta.project_slug;

            // First, we do some patch requests that should fail.
            // Failure because the user is not authorized.
            let resp = api
                .edit_project(
                    alpha_project_slug,
                    json!({
                        "name": "Test_Add_Project project - test 1",
                    }),
                    ENEMY_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::UNAUTHORIZED);

            // Failure because we are setting URL fields to invalid urls.
            for url_type in ["issues", "source", "wiki", "discord"] {
                let resp = api
                    .edit_project(
                        alpha_project_slug,
                        json!({
                            "link_urls": {
                                url_type: "not a url",
                            },
                        }),
                        USER_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::BAD_REQUEST);
            }

            let resp = api
                .edit_project(
                    alpha_project_slug,
                    json!({
                        "summary": "a".repeat(257),
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::BAD_REQUEST);
            let body: serde_json::Value = test::read_body_json(resp).await;
            assert_eq!(
                body["description"],
                "field summary failed validation with error: length"
            );
            assert!(body.get("details").is_none());

            // These values are not valid owner-requested visibilities.
            for req in ["unknown", "processing", "withheld", "scheduled"] {
                let resp = api
                    .edit_project(
                        alpha_project_slug,
                        json!({
                            "visibility": req,
                        }),
                        USER_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::BAD_REQUEST);
            }

            // Failure because these should not be able to be set by a non-mod
            for key in ["moderation_message", "moderation_message_body"] {
                let resp = api
                    .edit_project(
                        alpha_project_slug,
                        json!({
                            key: "test",
                        }),
                        USER_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::UNAUTHORIZED);

                // (should work for a mod, though)
                let resp = api
                    .edit_project(
                        alpha_project_slug,
                        json!({
                            key: "test",
                        }),
                        MOD_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::NO_CONTENT);
            }

            // Failed patch to alpha slug:
            // - slug collision with beta
            // - too short slug
            // - too long slug
            // - not url safe slug
            // - not url safe slug
            for slug in [
                beta_project_slug,
                "a",
                &"a".repeat(100),
                "not url safe%&^!#$##!@#$%^&*()",
            ] {
                let resp = api
                    .edit_project(
                        alpha_project_slug,
                        json!({
                            "slug": slug, // the other dummy project has this slug
                        }),
                        USER_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::BAD_REQUEST);
            }

            let before = api
                .get_project_deserialized(beta_project_slug, USER_USER_PAT)
                .await;
            assert!(before.in_review);

            // Visibility changes do not submit or cancel review.
            let resp = api
                .edit_project(
                    beta_project_slug,
                    json!({
                        "visibility": "private"
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);
            let after = api
                .get_project_deserialized(beta_project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                after.visibility,
                labrinth::models::projects::ProjectVisibility::Private
            );
            assert_eq!(after.in_review, before.in_review);
            assert_eq!(after.review_outcome, before.review_outcome);

            // Successful request to patch many fields.
            let resp = api
                .edit_project(
                    alpha_project_slug,
                    json!({
                        "slug": "newslug",
                        "categories": [DUMMY_CATEGORIES[0]],
                        "license_id": "MIT",
                        "link_urls":
                            {
                                "patreon": "https://patreon.com",
                                "issues": "https://github.com",
                                "discord": "https://discord.gg",
                                "wiki": "https://wiki.com"
                            }
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            // Old slug no longer works
            let resp = api.get_project(alpha_project_slug, USER_USER_PAT).await;
            assert_status!(&resp, StatusCode::NOT_FOUND);

            // New slug does work
            let project =
                api.get_project_deserialized("newslug", USER_USER_PAT).await;

            assert_eq!(project.slug.unwrap(), "newslug");
            assert_eq!(project.categories, vec![DUMMY_CATEGORIES[0]]);
            assert_eq!(project.license.id, "MIT");

            let link_urls = project.link_urls;
            assert_eq!(link_urls.len(), 4);
            assert_eq!(link_urls["patreon"].platform, "patreon");
            assert_eq!(link_urls["patreon"].url, "https://patreon.com");
            assert!(link_urls["patreon"].donation);
            assert_eq!(link_urls["issues"].platform, "issues");
            assert_eq!(link_urls["issues"].url, "https://github.com");
            assert!(!link_urls["issues"].donation);
            assert_eq!(link_urls["discord"].platform, "discord");
            assert_eq!(link_urls["discord"].url, "https://discord.gg");
            assert!(!link_urls["discord"].donation);
            assert_eq!(link_urls["wiki"].platform, "wiki");
            assert_eq!(link_urls["wiki"].url, "https://wiki.com");
            assert!(!link_urls["wiki"].donation);

            // Unset the set link_urls
            let resp = api
                .edit_project(
                    "newslug",
                    json!({
                        "link_urls":
                            {
                                "issues": null,
                            }
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);
            let project =
                api.get_project_deserialized("newslug", USER_USER_PAT).await;
            assert_eq!(project.link_urls.len(), 3);
            assert!(!project.link_urls.contains_key("issues"));
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_submit_invalid_project_for_review() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            reset_project_to_draft(
                &test_env.db,
                test_env.dummy.project_alpha.project_id_parsed,
            )
            .await
            .unwrap();

            let project_before = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project_before),
                LegacyProjectStatus::Draft
            );
            let original_description = project_before.description;

            let response = api
                .edit_project(
                    project_slug,
                    json!({
                        "description": "",
                        "in_review": true,
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let project_after = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project_after),
                LegacyProjectStatus::Draft
            );
            assert_eq!(project_after.description, original_description);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_moderator_can_edit_invalid_project_in_review() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "description": "" }),
                    MOD_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project = api
                .get_project_deserialized(project_slug, MOD_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project),
                LegacyProjectStatus::Processing
            );
            assert!(project.description.is_empty());
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_moderators_can_approve_invalid_project() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            for pat in [MOD_USER_PAT, ADMIN_USER_PAT] {
                let response = api
                    .edit_project(
                        project_slug,
                        json!({ "in_review": true, "description": "" }),
                        pat,
                    )
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);

                let response = api
                    .edit_project(
                        project_slug,
                        json!({ "review_outcome": "approved", "in_review": false }),
                        pat,
                    )
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);

                let project =
                    api.get_project_deserialized(project_slug, pat).await;
                assert_eq!(legacy_project_status(&project), LegacyProjectStatus::Approved);
                assert!(project.description.is_empty());
            }
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_review_state_change_permissions() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            reset_project_to_draft(
                &test_env.db,
                test_env.dummy.project_alpha.project_id_parsed,
            )
            .await
            .unwrap();

            // Submit for review
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            let project = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert!(project.in_review);
            let queued_before = project.queued;

            // Resubmitting while already in review is a no-op
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            let project = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert!(project.in_review);
            assert_eq!(project.queued, queued_before);

            // Cancelling review is still allowed
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": false }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            let project = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert!(!project.in_review);

            // Approve the project as a moderator
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "review_outcome": "approved", "in_review": false }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            // Non-moderators may not resubmit an approved project for review
            for edit in [
                json!({ "in_review": true }),
                json!({ "status": "processing" }),
            ] {
                let response =
                    api.edit_project(project_slug, edit, USER_USER_PAT).await;
                assert_status!(&response, StatusCode::UNAUTHORIZED);
            }
            let project = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project),
                LegacyProjectStatus::Approved
            );
            assert!(!project.in_review);

            // Moderators may still resubmit and cancel review
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": false }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_edit_invalid_project_in_review_rolls_back() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project_before = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project_before),
                LegacyProjectStatus::Processing
            );

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "description": "" }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let project_after = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;
            assert_eq!(
                legacy_project_status(&project_after),
                LegacyProjectStatus::Processing
            );
            assert_eq!(project_after.description, project_before.description);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_leaving_review_skips_validation() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;
            let original_project = api
                .get_project_deserialized(project_slug, USER_USER_PAT)
                .await;

            for (outcome, expected_status) in [
                (None, LegacyProjectStatus::Draft),
                (Some("rejected"), LegacyProjectStatus::Rejected),
            ] {
                if outcome.is_none() {
                    reset_project_to_draft(
                        &test_env.db,
                        test_env.dummy.project_alpha.project_id_parsed,
                    )
                    .await
                    .unwrap();
                }
                let response = api
                    .edit_project(
                        project_slug,
                        json!({
                            "description": original_project.description.clone(),
                            "in_review": true,
                        }),
                        ADMIN_USER_PAT,
                    )
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);

                let mut leave_review = json!({
                    "description": "",
                    "in_review": false,
                });
                if let Some(outcome) = outcome {
                    leave_review["review_outcome"] = json!(outcome);
                }
                let response = api
                    .edit_project(project_slug, leave_review, ADMIN_USER_PAT)
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);

                let project = api
                    .get_project_deserialized(project_slug, USER_USER_PAT)
                    .await;
                assert_eq!(legacy_project_status(&project), expected_status);
                assert!(project.description.is_empty());
            }
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_description_similarity_to_summary() {
    with_test_environment(
		None,
		|test_env: TestEnvironment<ApiV3>| async move {
			let api = &test_env.api;
			let project_slug = &test_env.dummy.project_alpha.project_slug;
			let summary = "Explore new worlds with configurable tools and adventures.";
			reset_project_to_draft(&test_env.db, test_env.dummy.project_alpha.project_id_parsed)
				.await
				.unwrap();
			let response = api
				.edit_project(project_slug, json!({ "summary": summary }), ADMIN_USER_PAT)
				.await;
			assert_status!(&response, StatusCode::NO_CONTENT);

			for (description, expected_match) in [
				(summary.to_string(), true),
				(format!("**{}**\n\n```yaml\nsetting: true\n```", summary.to_uppercase()), true),
				(format!("{summary} Players can discover custom structures, configure individual features, and follow detailed installation instructions for their preferred loader."), false),
				(String::new(), false),
			] {
				let response = api
					.edit_project(
						project_slug,
						json!({ "description": description }),
						USER_USER_PAT,
					)
					.await;
				assert_status!(&response, StatusCode::NO_CONTENT);

				let request = test::TestRequest::get()
					.uri(&format!("/v3/project/{project_slug}/validate"))
					.append_pat(USER_USER_PAT)
					.to_request();
				let response = api.call(request).await;
				assert_status!(&response, StatusCode::OK);
				let validation: serde_json::Value = test::read_body_json(response).await;
				let matching_nag = validation["nags"]
					.as_array()
					.unwrap()
					.iter()
					.find(|nag| nag["kind"] == "project_description_matches_summary");
				assert_eq!(matching_nag.is_some(), expected_match, "{description}");
				if let Some(nag) = matching_nag {
					assert_eq!(nag["severity"], "required");
				}
			}
		},
	)
	.await;
}

#[actix_rt::test]
async fn test_plugin_and_datapack_validation_use_mod_tags() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let mod_categories = api
                .get_categories_deserialized_common()
                .await
                .into_iter()
                .filter(|category| category.project_type == "mod")
                .map(|category| category.name)
                .collect::<Vec<_>>();
            assert!(mod_categories.len() > 8);

            for (project_type, loader, file) in [
                ("plugin", "bukkit", TestFile::build_random_plugin()),
                (
                    "datapack",
                    "datapack",
                    TestFile::build_random_datapack(),
                ),
            ] {
                let slug = format!("all-tags-selected-{project_type}");
                let modify_json = serde_json::from_value(json!([
                    { "op": "replace", "path": "/is_draft", "value": true },
                    { "op": "replace", "path": "/categories", "value": mod_categories[..3] },
                    { "op": "add", "path": "/additional_categories", "value": mod_categories[3..] },
                    { "op": "replace", "path": "/initial_versions/0/loaders", "value": [loader] },
                ]))
                .unwrap();
                let creation_data = get_public_project_creation_data(
                    &slug,
                    Some(file),
                    Some(modify_json),
                );
                let response =
                    api.create_project(creation_data, USER_USER_PAT).await;
                assert_status!(&response, StatusCode::OK);

                let request = test::TestRequest::get()
                    .uri(&format!("/v3/project/{slug}/validate"))
                    .append_pat(USER_USER_PAT)
                    .to_request();
                let response = api.call(request).await;
                assert_status!(&response, StatusCode::OK);
                let validation: serde_json::Value =
                    test::read_body_json(response).await;
                let nags = validation["nags"].as_array().unwrap();
                let all_tags_selected = nags
                    .iter()
                    .find(|nag| nag["kind"] == "all_tags_selected")
                    .expect("all shared mod tags should be detected as selected");

                assert_eq!(
                    all_tags_selected["details"]["total_available_tags"],
                    mod_categories.len()
                );
                assert!(nags.iter().all(|nag| nag["kind"] != "too_many_tags"));
            }
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_zero_available_tags_are_not_all_selected() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let creation_data = get_public_project_creation_data(
                "project-without-an-inferred-type",
                None,
                None,
            );
            let response =
                api.create_project(creation_data, USER_USER_PAT).await;
            assert_status!(&response, StatusCode::OK);

            let request = test::TestRequest::get()
                .uri("/v3/project/project-without-an-inferred-type/validate")
                .append_pat(USER_USER_PAT)
                .to_request();
            let response = api.call(request).await;
            assert_status!(&response, StatusCode::OK);
            let validation: serde_json::Value =
                test::read_body_json(response).await;

            assert!(
                validation["nags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|nag| nag["kind"] != "all_tags_selected")
            );
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_add_invalid_gallery_item_in_review_rolls_back() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project_before =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_before: serde_json::Value =
                test::read_body_json(project_before).await;

            let response = api
                .add_gallery_item(
                    project_slug,
                    DummyImage::SmallIcon.get_icon_data(),
                    false,
                    None,
                    Some("%EF%BC%A1".to_string()),
                    None,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let project_after =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_after: serde_json::Value =
                test::read_body_json(project_after).await;
            assert_eq!(project_after["gallery"], project_before["gallery"]);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_edit_invalid_gallery_item_in_review_rolls_back() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            let response = api
                .add_gallery_item(
                    project_slug,
                    DummyImage::SmallIcon.get_icon_data(),
                    true,
                    None,
                    Some("valid-gallery-description".to_string()),
                    None,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project_before =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_before: serde_json::Value =
                test::read_body_json(project_before).await;
            let gallery_url =
                project_before["gallery"][0]["url"].as_str().unwrap();

            let response = api
                .edit_gallery_item(
                    project_slug,
                    gallery_url,
                    vec![("name".to_string(), "Ａ".to_string())]
                        .into_iter()
                        .collect(),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let project_after =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_after: serde_json::Value =
                test::read_body_json(project_after).await;
            assert_eq!(project_after["gallery"], project_before["gallery"]);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_delete_gallery_item_from_invalid_project_in_review_rolls_back() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;

            let response = api
                .add_gallery_item(
                    project_slug,
                    DummyImage::SmallIcon.get_icon_data(),
                    true,
                    None,
                    Some("valid-gallery-description".to_string()),
                    None,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            reset_project_to_draft(
                &test_env.db,
                test_env.dummy.project_alpha.project_id_parsed,
            )
            .await
            .unwrap();

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "description": "" }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let project_before =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_before: serde_json::Value =
                test::read_body_json(project_before).await;
            let gallery_url =
                project_before["gallery"][0]["url"].as_str().unwrap();

            let response = api
                .remove_gallery_item(project_slug, gallery_url, USER_USER_PAT)
                .await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let project_after =
                api.get_project(project_slug, USER_USER_PAT).await;
            let project_after: serde_json::Value =
                test::read_body_json(project_after).await;
            assert_eq!(project_after["gallery"], project_before["gallery"]);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_edit_invalid_disclosures_in_review_rolls_back() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project_slug = &test_env.dummy.project_alpha.project_slug;
            let disclosures_uri =
                format!("/v3/project/{project_slug}/disclosures");

            let response = api
                .edit_project(
                    project_slug,
                    json!({ "in_review": true }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);

            let request = test::TestRequest::get()
                .uri(&disclosures_uri)
                .append_pat(USER_USER_PAT)
                .to_request();
            let response = api.call(request).await;
            assert_status!(&response, StatusCode::OK);
            let disclosures_before: serde_json::Value =
                test::read_body_json(response).await;

            let request = test::TestRequest::patch()
                .uri(&disclosures_uri)
                .append_pat(USER_USER_PAT)
                .set_json(json!({
                    "set": [{
                        "type": "advertisements",
                        "note": "<strong>sponsored</strong>",
                    }],
                    "remove": [],
                }))
                .to_request();
            let response = api.call(request).await;
            assert_status!(&response, StatusCode::BAD_REQUEST);

            let request = test::TestRequest::get()
                .uri(&disclosures_uri)
                .append_pat(USER_USER_PAT)
                .to_request();
            let response = api.call(request).await;
            assert_status!(&response, StatusCode::OK);
            let disclosures_after: serde_json::Value =
                test::read_body_json(response).await;
            assert_eq!(disclosures_after, disclosures_before);
        },
    )
    .await;
}

#[actix_rt::test]
pub async fn test_patch_v3() {
    // Hits V3-specific patchable fields
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;

            let alpha_project_slug = &test_env.dummy.project_alpha.project_slug;

            // Successful request to patch many fields.
            let resp = api
                .edit_project(
                    alpha_project_slug,
                    json!({
                        "name": "New successful title",
                        "summary": "New successful summary",
                        "description": "New successful description",
                    }),
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            let project = api
                .get_project_deserialized(alpha_project_slug, USER_USER_PAT)
                .await;

            assert_eq!(project.name, "New successful title");
            assert_eq!(project.summary, "New successful summary");
            assert_eq!(project.description, "New successful description");
        },
    )
    .await;
}

#[actix_rt::test]
pub async fn test_bulk_edit_categories() {
    with_test_environment_all(None, |test_env| async move {
        let api = &test_env.api;
        let alpha_project_id: &str = &test_env.dummy.project_alpha.project_id;
        let beta_project_id: &str = &test_env.dummy.project_beta.project_id;

        let resp = api
            .edit_project_bulk(
                &[alpha_project_id, beta_project_id],
                json!({
                    "categories": [DUMMY_CATEGORIES[0], DUMMY_CATEGORIES[3]],
                    "add_categories": [DUMMY_CATEGORIES[1], DUMMY_CATEGORIES[2]],
                    "remove_categories": [DUMMY_CATEGORIES[3]],
                    "additional_categories": [DUMMY_CATEGORIES[4], DUMMY_CATEGORIES[6]],
                    "add_additional_categories": [DUMMY_CATEGORIES[5]],
                    "remove_additional_categories": [DUMMY_CATEGORIES[6]],
                }),
                ADMIN_USER_PAT,
            )
            .await;
        assert_status!(&resp, StatusCode::NO_CONTENT);

        let alpha_body = api
            .get_project_deserialized_common(alpha_project_id, ADMIN_USER_PAT)
            .await;
        assert_eq!(alpha_body.categories, DUMMY_CATEGORIES[0..=2]);
        assert_eq!(alpha_body.additional_categories, DUMMY_CATEGORIES[4..=5]);

        let beta_body = api
            .get_project_deserialized_common(beta_project_id, ADMIN_USER_PAT)
            .await;
        assert_eq!(beta_body.categories, alpha_body.categories);
        assert_eq!(
            beta_body.additional_categories,
            alpha_body.additional_categories,
        );
    })
    .await;
}

#[actix_rt::test]
pub async fn test_bulk_edit_links() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let alpha_project_id: &str =
                &test_env.dummy.project_alpha.project_id;
            let beta_project_id: &str = &test_env.dummy.project_beta.project_id;

            // Sets links for issue, source, wiki, and patreon for all projects
            // The first loop, sets issue, the second, clears it for all projects.
            for issues in [Some("https://www.issues.com"), None] {
                let resp = api
                    .edit_project_bulk(
                        &[alpha_project_id, beta_project_id],
                        json!({
                            "link_urls": {
                                "issues": issues,
                                "wiki": "https://wiki.com",
                                "patreon": "https://patreon.com",
                            },
                        }),
                        ADMIN_USER_PAT,
                    )
                    .await;
                assert_status!(&resp, StatusCode::NO_CONTENT);

                let alpha_body = api
                    .get_project_deserialized(alpha_project_id, ADMIN_USER_PAT)
                    .await;
                if let Some(issues) = issues {
                    assert_eq!(alpha_body.link_urls.len(), 3);
                    assert_eq!(alpha_body.link_urls["issues"].url, issues);
                } else {
                    assert_eq!(alpha_body.link_urls.len(), 2);
                    assert!(!alpha_body.link_urls.contains_key("issues"));
                }
                assert_eq!(
                    alpha_body.link_urls["wiki"].url,
                    "https://wiki.com"
                );
                assert_eq!(
                    alpha_body.link_urls["patreon"].url,
                    "https://patreon.com"
                );

                let beta_body = api
                    .get_project_deserialized(beta_project_id, ADMIN_USER_PAT)
                    .await;
                assert_eq!(beta_body.categories, alpha_body.categories);
                assert_eq!(
                    beta_body.additional_categories,
                    alpha_body.additional_categories,
                );
            }
        },
    )
    .await;
}

#[actix_rt::test]
async fn permissions_patch_project_v3() {
    with_test_environment(Some(8), |test_env: TestEnvironment<ApiV3>| async move {
        let alpha_project_id = &test_env.dummy.project_alpha.project_id;
        let alpha_team_id = &test_env.dummy.project_alpha.team_id;

        let api = &test_env.api;
        // TODO: This should be a separate test from v3
        // - only a couple of these fields are v3-specific
        // once we have permissions/scope tests setup to not just take closures, we can split this up

        // For each permission covered by EDIT_DETAILS, ensure the permission is required
        let edit_details = ProjectPermissions::EDIT_DETAILS;
        let test_pairs = [
            // Body and visibility tested separately
            ("slug", json!("")), // generated in the test to not collide slugs
            ("name", json!("randomname")),
            ("description", json!("randomdescription")),
            ("categories", json!(["combat", "economy"])),
            ("additional_categories", json!(["decoration"])),
            (
                "links",
                json!({
                    "issues": "https://issues.com",
                    "source": "https://source.com",
                }),
            ),
            ("license_id", json!("MIT")),
        ];

        futures::stream::iter(test_pairs)
            .map(|(key, value)| {
                let test_env = test_env.clone();
                async move {
                    let req_gen = |ctx: PermissionsTestContext| {
                        let value = value.clone();
                        async move {
                            api.edit_project(
                                &ctx.project_id.unwrap(),
                                json!({
                                    key: if key == "slug" {
                                        json!(generate_random_name("randomslug"))
                                    } else {
                                        value.clone()
                                    },
                                }),
                                ctx.test_pat.as_deref(),
                            )
                            .await
                        }
                    };
                    PermissionsTest::new(&test_env)
                        .simple_project_permissions_test(edit_details, req_gen)
                        .await
                        .into_iter();
                }
            })
            .buffer_unordered(4)
            .collect::<Vec<_>>()
            .await;

        // Test owner-requested visibility
        // This requires a project with a version, so we use alpha_project_id
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project(
                &ctx.project_id.unwrap(),
                json!({
                    "visibility": "private",
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();

        // Bulk patch projects
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project_bulk(
                &[&ctx.project_id.unwrap()],
                json!({
                    "name": "randomname",
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();

        // Edit body
        // Cannot bulk edit body
        let edit_body = ProjectPermissions::EDIT_BODY;
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project(
                &ctx.project_id.unwrap(),
                json!({
                    "description": "new description!",
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .simple_project_permissions_test(edit_body, req_gen)
            .await
            .unwrap();
    })
    .await;
}

// TODO: Project scheduling has been temporarily disabled, so this test is disabled as well
// #[actix_rt::test]
// async fn permissions_schedule() {
//     with_test_environment(None, |test_env : TestEnvironment<ApiV3>| async move {
//         let DummyProjectAlpha {
//             project_id: alpha_project_id,
//             team_id: alpha_team_id,
//             ..
//         } = &test_env.dummy.project_alpha;
//         let DummyProjectBeta {
//             project_id: beta_project_id,
//             version_id: beta_version_id,
//             team_id: beta_team_id,
//             ..
//         } = &test_env.dummy.project_beta;

//         let edit_details = ProjectPermissions::EDIT_DETAILS;
//         let api = &test_env.api;

//         // Approve beta version as private so we can schedule it
//         let resp = api
//             .edit_version(
//                 beta_version_id,
//                 json!({
//                     "status": "unlisted"
//                 }),
//                 MOD_USER_PAT,
//             )
//             .await;
//         assert_status!(&resp, StatusCode::NO_CONTENT);

//         // Schedule version
//         let req_gen = |ctx: PermissionsTestContext| async move {
//             api.schedule_version(
//                 beta_version_id,
//                 "archived",
//                 Utc::now() + Duration::days(1),
//                 ctx.test_pat.as_deref(),
//             )
//             .await
//         };
//         PermissionsTest::new(&test_env)
//             .with_existing_project(beta_project_id, beta_team_id)
//             .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
//             .simple_project_permissions_test(edit_details, req_gen)
//             .await
//             .unwrap();
//     }).await
// }

// Not covered by PATCH /project
#[actix_rt::test]
async fn permissions_edit_details() {
    with_test_environment_all(Some(10), |test_env| async move {
        let DummyProjectAlpha {
            project_id: alpha_project_id,
            team_id: alpha_team_id,
            ..
        } = &test_env.dummy.project_alpha;

        let edit_details = ProjectPermissions::EDIT_DETAILS;
        let api = &test_env.api;

        // Icon edit
        // Uses alpha project to delete this icon
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project_icon(
                &ctx.project_id.unwrap(),
                Some(DummyImage::SmallIcon.get_icon_data()),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();

        // Icon delete
        // Uses alpha project to delete added icon
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project_icon(
                &ctx.project_id.unwrap(),
                None,
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();

        // Add gallery item
        // Uses alpha project to add gallery item so we can get its url
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.add_gallery_item(
                &ctx.project_id.unwrap(),
                DummyImage::SmallIcon.get_icon_data(),
                true,
                None,
                None,
                None,
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();
        // Get project, as we need the gallery image url
        let resp = api.get_project(alpha_project_id, USER_USER_PAT).await;
        let project: serde_json::Value = test::read_body_json(resp).await;
        let gallery_url = project["gallery"][0]["url"].as_str().unwrap();

        // Edit gallery item
        // Uses alpha project to edit gallery item
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_gallery_item(
                &ctx.project_id.unwrap(),
                gallery_url,
                vec![("description".to_string(), "new caption!".to_string())]
                    .into_iter()
                    .collect(),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();

        // Remove gallery item
        // Uses alpha project to remove gallery item
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.remove_gallery_item(
                &ctx.project_id.unwrap(),
                gallery_url,
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_details, req_gen)
            .await
            .unwrap();
    })
    .await;
}

#[actix_rt::test]
async fn permissions_upload_version() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let alpha_project_id = &test_env.dummy.project_alpha.project_id;
            let alpha_version_id = &test_env.dummy.project_alpha.version_id;
            let alpha_team_id = &test_env.dummy.project_alpha.team_id;
            let alpha_file_hash = &test_env.dummy.project_alpha.file_hash;

            let api = &test_env.api;

            let upload_version = ProjectPermissions::UPLOAD_VERSION;
            // Upload version with basic-mod.jar
            let req_gen = |ctx: PermissionsTestContext| async move {
                let project_id = ctx.project_id.unwrap();
                let project_id = ProjectId(parse_base62(&project_id).unwrap());
                api.add_public_version(
                    project_id,
                    "1.0.0",
                    TestFile::BasicMod,
                    None,
                    None,
                    ctx.test_pat.as_deref(),
                )
                .await
            };
            PermissionsTest::new(&test_env)
                .simple_project_permissions_test(upload_version, req_gen)
                .await
                .unwrap();

            // Upload file to existing version
            // Uses alpha project, as it has an existing version
            let req_gen = |ctx: PermissionsTestContext| async move {
                api.upload_file_to_version(
                    alpha_version_id,
                    &TestFile::BasicModDifferent,
                    ctx.test_pat.as_deref(),
                )
                .await
            };
            PermissionsTest::new(&test_env)
                .with_existing_project(alpha_project_id, alpha_team_id)
                .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
                .simple_project_permissions_test(upload_version, req_gen)
                .await
                .unwrap();

            // Patch version
            // Uses alpha project, as it has an existing version
            let req_gen = |ctx: PermissionsTestContext| async move {
                api.edit_version(
                    alpha_version_id,
                    json!({
                        "name": "Basic Mod",
                    }),
                    ctx.test_pat.as_deref(),
                )
                .await
            };
            PermissionsTest::new(&test_env)
                .with_existing_project(alpha_project_id, alpha_team_id)
                .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
                .simple_project_permissions_test(upload_version, req_gen)
                .await
                .unwrap();

            // Delete version file
            // Uses alpha project, as it has an existing version
            let delete_version = ProjectPermissions::DELETE_VERSION;
            let req_gen = |ctx: PermissionsTestContext| async move {
                api.remove_version_file(
                    alpha_file_hash,
                    ctx.test_pat.as_deref(),
                )
                .await
            };

            PermissionsTest::new(&test_env)
                .with_existing_project(alpha_project_id, alpha_team_id)
                .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
                .simple_project_permissions_test(delete_version, req_gen)
                .await
                .unwrap();

            // Delete version
            // Uses alpha project, as it has an existing version
            let req_gen = |ctx: PermissionsTestContext| async move {
                api.remove_version(alpha_version_id, ctx.test_pat.as_deref())
                    .await
            };
            PermissionsTest::new(&test_env)
                .with_existing_project(alpha_project_id, alpha_team_id)
                .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
                .simple_project_permissions_test(delete_version, req_gen)
                .await
                .unwrap();
        },
    )
    .await;
}

#[actix_rt::test]
async fn permissions_manage_invites() {
    // Add member, remove member, edit member
    with_test_environment_all(None, |test_env| async move {
        let alpha_project_id = &test_env.dummy.project_alpha.project_id;
        let alpha_team_id = &test_env.dummy.project_alpha.team_id;

        let api = &test_env.api;
        let manage_invites = ProjectPermissions::MANAGE_INVITES;

        // Add member
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.add_user_to_team(
                &ctx.team_id.unwrap(),
                MOD_USER_ID,
                Some(ProjectPermissions::empty()),
                None,
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(manage_invites, req_gen)
            .await
            .unwrap();

        // Edit member
        let edit_member = ProjectPermissions::EDIT_MEMBER;
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_team_member(
                &ctx.team_id.unwrap(),
                MOD_USER_ID,
                json!({
                    "permissions": 0,
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(edit_member, req_gen)
            .await
            .unwrap();

        // remove member
        // requires manage_invites if they have not yet accepted the invite
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.remove_from_team(
                &ctx.team_id.unwrap(),
                MOD_USER_ID,
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(manage_invites, req_gen)
            .await
            .unwrap();

        // re-add member for testing
        let resp = api
            .add_user_to_team(
                alpha_team_id,
                MOD_USER_ID,
                Some(ProjectPermissions::empty()),
                None,
                ADMIN_USER_PAT,
            )
            .await;
        assert_status!(&resp, StatusCode::NO_CONTENT);

        // Accept invite
        let resp = api.join_team(alpha_team_id, MOD_USER_PAT).await;
        assert_status!(&resp, StatusCode::NO_CONTENT);

        // remove existing member (requires remove_member)
        let remove_member = ProjectPermissions::REMOVE_MEMBER;
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.remove_from_team(
                &ctx.team_id.unwrap(),
                MOD_USER_ID,
                ctx.test_pat.as_deref(),
            )
            .await
        };

        PermissionsTest::new(&test_env)
            .with_existing_project(alpha_project_id, alpha_team_id)
            .with_user(FRIEND_USER_ID, FRIEND_USER_PAT, true)
            .simple_project_permissions_test(remove_member, req_gen)
            .await
            .unwrap();
    })
    .await;
}

#[actix_rt::test]
async fn permissions_delete_project() {
    // Add member, remove member, edit member
    with_test_environment_all(None, |test_env| async move {
        let delete_project = ProjectPermissions::DELETE_PROJECT;
        let api = &test_env.api;
        // Delete project
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.remove_project(
                &ctx.project_id.unwrap(),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .simple_project_permissions_test(delete_project, req_gen)
            .await
            .unwrap();

        test_env.cleanup().await;
    })
    .await;
}

#[actix_rt::test]
async fn project_permissions_consistency_test() {
    with_test_environment_all(Some(10), |test_env| async move {
        // Test that the permissions are consistent with each other
        // For example, if we get the projectpermissions directly, from an organization's defaults, overridden, etc, they should all be correct & consistent
        let api = &test_env.api;
        // Full project permissions test with EDIT_DETAILS
        let success_permissions = ProjectPermissions::EDIT_DETAILS;
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project(
                &ctx.project_id.unwrap(),
                json!({
                    "categories": [],
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .full_project_permissions_test(success_permissions, req_gen)
            .await
            .unwrap();

        // We do a test with more specific permissions, to ensure that *exactly* the permissions at each step are as expected
        let success_permissions = ProjectPermissions::EDIT_DETAILS
            | ProjectPermissions::REMOVE_MEMBER
            | ProjectPermissions::DELETE_VERSION
            | ProjectPermissions::VIEW_PAYOUTS;
        let req_gen = |ctx: PermissionsTestContext| async move {
            api.edit_project(
                &ctx.project_id.unwrap(),
                json!({
                    "categories": [],
                }),
                ctx.test_pat.as_deref(),
            )
            .await
        };
        PermissionsTest::new(&test_env)
            .full_project_permissions_test(success_permissions, req_gen)
            .await
            .unwrap();
    })
    .await;
}

// TODO: Re-add this if we want to match v3 Projects structure to v3 Search Result structure, otherwise, delete
// #[actix_rt::test]
// async fn align_search_projects() {
//     // Test setup and dummy data
//     with_test_environment(Some(10), |test_env: TestEnvironment<ApiV3>| async move {
//         setup_search_projects(&test_env).await;

//         let api = &test_env.api;
//         let test_name = test_env.db.database_name.clone();

//         let projects = api
//             .search_deserialized(
//                 Some(&format!("\"&{test_name}\"")),
//                 Some(json!([["categories:fabric"]])),
//                 USER_USER_PAT,
//             )
//             .await;

//         for project in projects.hits {
//             let project_model = api
//                 .get_project(&project.id.to_string(), USER_USER_PAT)
//                 .await;
//             assert_status!(&project_model, StatusCode::OK);
//             let mut project_model: Project = test::read_body_json(project_model).await;

//             // Body/description is huge- don't store it in search, so it's StatusCode::OK if they differ here
//             // (Search should return "")
//             project_model.description = "".into();

//             let project_model = serde_json::to_value(project_model).unwrap();
//             let searched_project_serialized = serde_json::to_value(project).unwrap();
//             assert_eq!(project_model, searched_project_serialized);
//         }
//     })
//     .await
// }

#[actix_rt::test]
async fn projects_various_visibility() {
    // For testing the filter_visible_projects and is_visible_project
    with_test_environment(
        None,
        |env: common::environment::TestEnvironment<ApiV3>| async move {
            let DummyProjectAlpha {
                project_id: alpha_project_id,
                project_id_parsed: alpha_project_id_parsed,
                ..
            } = &env.dummy.project_alpha;
            let DummyProjectBeta {
                project_id: beta_project_id,
                project_id_parsed: beta_project_id_parsed,
                ..
            } = &env.dummy.project_beta;
            let DummyOrganizationZeta {
                organization_id: zeta_organization_id,
                team_id: zeta_team_id,
                ..
            } = &env.dummy.organization_zeta;

            // Invite friend to org zeta and accept it
            let resp = env
                .api
                .add_user_to_team(
                    zeta_team_id,
                    FRIEND_USER_ID,
                    Some(ProjectPermissions::empty()),
                    None,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);
            let resp = env.api.join_team(zeta_team_id, FRIEND_USER_PAT).await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            let visible_pat_pairs = vec![
                (&alpha_project_id_parsed, USER_USER_PAT, StatusCode::OK),
                (&alpha_project_id_parsed, FRIEND_USER_PAT, StatusCode::OK),
                (&alpha_project_id_parsed, ENEMY_USER_PAT, StatusCode::OK),
                (&beta_project_id_parsed, USER_USER_PAT, StatusCode::OK),
                (
                    &beta_project_id_parsed,
                    FRIEND_USER_PAT,
                    StatusCode::NOT_FOUND,
                ),
                (
                    &beta_project_id_parsed,
                    ENEMY_USER_PAT,
                    StatusCode::NOT_FOUND,
                ),
            ];

            // Tests get_project, a route that uses is_visible_project
            for (project_id, pat, expected_status) in visible_pat_pairs {
                let resp =
                    env.api.get_project(&project_id.to_string(), pat).await;
                assert_status!(&resp, expected_status);
            }

            // Test get_user_projects, a route that uses filter_visible_projects
            let visible_pat_pairs = vec![
                (USER_USER_PAT, 2),
                (FRIEND_USER_PAT, 1),
                (ENEMY_USER_PAT, 1),
            ];
            for (pat, expected_count) in visible_pat_pairs {
                let projects = env
                    .api
                    .get_user_projects_deserialized_common(USER_USER_ID, pat)
                    .await;
                assert_eq!(projects.len(), expected_count);
            }

            // Add projects to org zeta
            let resp = env
                .api
                .organization_add_project(
                    zeta_organization_id,
                    alpha_project_id,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::OK);
            let resp = env
                .api
                .organization_add_project(
                    zeta_organization_id,
                    beta_project_id,
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::OK);

            // Test get_project, a route that uses is_visible_project
            let visible_pat_pairs = vec![
                (&alpha_project_id_parsed, USER_USER_PAT, StatusCode::OK),
                (&alpha_project_id_parsed, FRIEND_USER_PAT, StatusCode::OK),
                (&alpha_project_id_parsed, ENEMY_USER_PAT, StatusCode::OK),
                (&beta_project_id_parsed, USER_USER_PAT, StatusCode::OK),
                (&beta_project_id_parsed, FRIEND_USER_PAT, StatusCode::OK),
                (
                    &beta_project_id_parsed,
                    ENEMY_USER_PAT,
                    StatusCode::NOT_FOUND,
                ),
            ];

            for (project_id, pat, expected_status) in visible_pat_pairs {
                let resp =
                    env.api.get_project(&project_id.to_string(), pat).await;
                assert_status!(&resp, expected_status);
            }

            // Test get_user_projects, a route that uses filter_visible_projects
            let visible_pat_pairs = vec![
                (USER_USER_PAT, 2),
                (FRIEND_USER_PAT, 2),
                (ENEMY_USER_PAT, 1),
            ];
            for (pat, expected_count) in visible_pat_pairs {
                let projects = env
                    .api
                    .get_projects(&[alpha_project_id, beta_project_id], pat)
                    .await;
                let projects: Vec<CommonProject> =
                    test::read_body_json(projects).await;
                assert_eq!(projects.len(), expected_count);
            }
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_thread_deleted_with_project() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;

            let alpha_project_id = &test_env.dummy.project_alpha.project_id;
            let alpha_thread_id = &test_env.dummy.project_alpha.thread_id;

            // Verify the thread exists initially
            let resp = api.get_thread(alpha_thread_id, USER_USER_PAT).await;
            assert_status!(&resp, StatusCode::OK);

            // Write a message to the thread to confirm it's working
            let resp = api
                .write_to_thread(
                    alpha_thread_id,
                    "text",
                    "Test message before project deletion",
                    USER_USER_PAT,
                )
                .await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            // Check that the thread exists before project deletion
            // Use a moderator PAT since moderation threads are not visible to users
            let resp = api.get_thread(alpha_thread_id, MOD_USER_PAT).await;
            assert_status!(&resp, StatusCode::OK);

            // Delete the project
            let resp =
                api.remove_project(alpha_project_id, USER_USER_PAT).await;
            assert_status!(&resp, StatusCode::NO_CONTENT);

            // Check that the thread still exists after project deletion
            // Also use mod PAT here
            let resp = api.get_thread(alpha_thread_id, MOD_USER_PAT).await;
            assert_status!(&resp, StatusCode::OK);
        },
    )
    .await;
}

// Route tests:
// TODO: Missing routes on projects
// TODO: using permissions/scopes, can we SEE projects existence that we are not allowed to? (ie 401 instead of 404)

// Permissions:
// TODO: permissions VIEW_PAYOUTS currently is unused. Add tests when it is used.
// TODO: permissions VIEW_ANALYTICS currently is unused. Add tests when it is used.

#[actix_rt::test]
async fn test_draft_description_save_allows_required_nags() {
    with_test_environment(None, |test_env: TestEnvironment<ApiV3>| async move {
		let api = &test_env.api;
		let slug = &test_env.dummy.project_alpha.project_slug;
		reset_project_to_draft(&test_env.db, test_env.dummy.project_alpha.project_id_parsed)
			.await
			.unwrap();

		let response = api.edit_project(slug, json!({ "description": "Too short" }), USER_USER_PAT).await;
		assert_status!(&response, StatusCode::NO_CONTENT);
		let after = api.get_project_deserialized(slug, USER_USER_PAT).await;
		assert_eq!(after.description, "Too short");

		let description = "Players can discover custom structures throughout their worlds, configure individual features to suit their play style, and follow the installation instructions to get started with their preferred loader.\n\n![](data:image/png;base64,AA==)";
		let response = api.edit_project(slug, json!({ "description": description }), USER_USER_PAT).await;
		assert_status!(&response, StatusCode::NO_CONTENT);
		let after = api.get_project_deserialized(slug, USER_USER_PAT).await;
		assert_eq!(after.description, description);
		let request = test::TestRequest::get()
			.uri(&format!("/v3/project/{slug}/validate"))
			.append_pat(USER_USER_PAT)
			.to_request();
		let response = api.call(request).await;
		assert_status!(&response, StatusCode::OK);
		let validation: serde_json::Value = test::read_body_json(response).await;
		assert!(validation["nags"].as_array().unwrap().iter().any(|nag| nag["kind"] == "missing_alt_text" && nag["severity"] == "warning"));
	}).await;
}

async fn queue_project_for_technical_review(
    test_env: &TestEnvironment<ApiV3>,
    patch: serde_json::Value,
    issue_facets: Vec<Vec<serde_json::Value>>,
) {
    let project = &test_env.dummy.project_alpha;
    let response = test_env
        .api
        .edit_project(&project.project_id, patch, ADMIN_USER_PAT)
        .await;
    assert_status!(&response, StatusCode::NO_CONTENT);

    if !issue_facets.is_empty() {
        let issues = issue_facets
            .into_iter()
            .map(|facets| {
                let facets = facets
                    .into_iter()
                    .map(|what| json!({ "what": what }))
                    .collect::<Vec<_>>();
                json!({
                    "why": { "message": "Technical review exit regression" },
                    "facets": facets,
                })
            })
            .collect::<Vec<_>>();
        let response = test_env
            .api
            .call(
                test::TestRequest::put()
                    .uri(&format!("/v3/thread/{}/issue", project.thread_id))
                    .append_pat(MOD_USER_PAT)
                    .set_json(json!({ "issues": issues }))
                    .to_request(),
            )
            .await;
        assert_status!(&response, StatusCode::NO_CONTENT);
    }

    let project_id = DBProjectId::from(project.project_id_parsed);
    let mut txn = test_env.db.pool.begin().await.unwrap();
    labrinth::routes::internal::delphi::tech_review_queue::add_projects(
        &[project_id],
        &mut txn,
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
}

async fn assert_no_technical_review_auto_approval(
    test_env: &TestEnvironment<ApiV3>,
    expected_status: LegacyProjectStatus,
    expected_verdicts: &[&str],
) {
    let project = &test_env.dummy.project_alpha;
    let after = test_env
        .api
        .get_project_deserialized(&project.project_id, MOD_USER_PAT)
        .await;
    assert_eq!(legacy_project_status(&after), expected_status);

    let queued = sqlx::query_scalar!(
        r#"
		SELECT EXISTS (
			SELECT 1 FROM delphi_tech_review_queue WHERE project_id = $1
		) AS "exists!"
		"#,
        DBProjectId::from(project.project_id_parsed).0,
    )
    .fetch_one(&**test_env.db.ro_pool)
    .await
    .unwrap();
    assert!(!queued);

    let response = test_env
        .api
        .get_thread(&project.thread_id, MOD_USER_PAT)
        .await;
    assert_status!(&response, StatusCode::OK);
    let thread: serde_json::Value = test::read_body_json(response).await;
    assert!(
        !thread["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| { message["body"]["type"] == "auto_approval" })
    );
    let issues = thread["issues"].as_array().unwrap();
    assert_eq!(issues.len(), expected_verdicts.len());
    let mut actual_verdicts = issues
        .iter()
        .map(|issue| {
            for facet in issue["facets"].as_array().unwrap() {
                assert_eq!(facet["user_addressed"], false);
                assert_eq!(facet["moderator_verified"], false);
            }
            issue["verdict"].as_str().unwrap()
        })
        .collect::<Vec<_>>();
    actual_verdicts.sort_unstable();
    let mut expected_verdicts = expected_verdicts.to_vec();
    expected_verdicts.sort_unstable();
    assert_eq!(actual_verdicts, expected_verdicts);
}

#[actix_rt::test]
async fn test_safe_technical_review_exit_defers_automatic_approval() {
    use labrinth::database::models::DBUserId;
    use labrinth::database::models::notification_item::DBNotification;
    use labrinth::routes::internal::delphi::tech_review_queue;

    for (requested_status, old_status) in [
        LegacyProjectStatus::Approved,
        LegacyProjectStatus::Unlisted,
        LegacyProjectStatus::Private,
    ]
    .into_iter()
    .flat_map(|status| {
        [
            LegacyProjectStatus::Processing,
            LegacyProjectStatus::Rejected,
        ]
        .map(|old_status| (status, old_status))
    }) {
        with_test_environment(
            None,
            move |test_env: TestEnvironment<ApiV3>| async move {
                let api = &test_env.api;
                let project = &test_env.dummy.project_alpha;
                queue_project_for_technical_review(
					&test_env,
					json!({
                        "in_review": old_status == LegacyProjectStatus::Processing,
                        "review_outcome": if old_status == LegacyProjectStatus::Rejected { "rejected" } else { "approved" },
                        "visibility": if requested_status == LegacyProjectStatus::Approved { "public" } else { requested_status.as_str() },
                    }),
					vec![
						vec![
							json!({ "type": "remove_tags", "value": { "tags": ["magic"] } }),
							json!({ "type": "remove_tags", "value": { "tags": ["combat"] } }),
						],
						vec![
							json!({ "type": "remove_tags", "value": { "tags": ["economy"] } }),
						],
					],
				)
				.await;
                if old_status == LegacyProjectStatus::Rejected {
                    let mut txn = test_env.db.pool.begin().await.unwrap();
                    tech_review_queue::remove_projects(
						&[DBProjectId::from(project.project_id_parsed)],
						tech_review_queue::TechReviewRemovalReason::ScanCompleted,
						&mut txn,
					).await.unwrap();
                    txn.commit().await.unwrap();
                }

                let before = api
                    .get_project_deserialized(&project.project_id, MOD_USER_PAT)
                    .await;
                assert_eq!(legacy_project_status(&before), old_status);
                let response = api
                    .call(
                        test::TestRequest::get()
                            .uri(&format!(
                                "/v3/project/{}/validate",
                                project.project_id
                            ))
                            .append_pat(MOD_USER_PAT)
                            .to_request(),
                    )
                    .await;
                assert_status!(&response, StatusCode::OK);
                let validation: serde_json::Value =
                    test::read_body_json(response).await;
                assert!(
                    validation["nags"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|nag| nag["severity"] != "required")
                );

                let response =
                    api.get_thread(&project.thread_id, MOD_USER_PAT).await;
                assert_status!(&response, StatusCode::OK);
                let thread: serde_json::Value =
                    test::read_body_json(response).await;
                assert_eq!(thread["issues"].as_array().unwrap().len(), 2);
                for issue in thread["issues"].as_array().unwrap() {
                    assert_eq!(issue["verdict"], "resolved");
                    for facet in issue["facets"].as_array().unwrap() {
                        assert_eq!(facet["user_addressed"], false);
                        assert_eq!(facet["moderator_verified"], false);
                    }
                }
                let response = api
                    .get_user_notifications(USER_USER_ID, USER_USER_PAT)
                    .await;
                assert_status!(&response, StatusCode::OK);
                let notifications_before: Vec<serde_json::Value> =
                    test::read_body_json(response).await;
                let stored_notifications_before = DBNotification::get_all_user(
                    DBUserId(USER_USER_ID_PARSED),
                    &**test_env.db.ro_pool,
                )
                .await
                .unwrap();

                let request = if old_status == LegacyProjectStatus::Processing {
                    test::TestRequest::post()
                        .uri(&format!(
                            "/_internal/moderation/tech-review/submit/{}",
                            project.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .set_json(json!({ "verdict": "safe" }))
                } else {
                    test::TestRequest::patch()
                        .uri(&format!("/v3/project/{}", project.project_id))
                        .append_pat(USER_USER_PAT)
                        .set_json(json!({ "in_review": true }))
                };
                let response = api.call(request.to_request()).await;
                assert_status!(&response, StatusCode::NO_CONTENT);

                let after = api
                    .get_project_deserialized(
                        &project.project_id,
                        USER_USER_PAT,
                    )
                    .await;
                assert_eq!(legacy_project_status(&after), LegacyProjectStatus::Processing);
                assert_eq!(
                    serde_json::to_value(labrinth::models::v2::projects::ProjectStatus::from_visibility(after.visibility)).unwrap(),
                    requested_status.as_str(),
                );
                assert_eq!(after.review_outcome, before.review_outcome);
                assert!(after.in_review);
                let queued = sqlx::query_scalar!(
                    r#"
		SELECT EXISTS (
			SELECT 1 FROM delphi_tech_review_queue WHERE project_id = $1
		) AS "exists!"
		"#,
                    DBProjectId::from(project.project_id_parsed).0,
                )
                .fetch_one(&**test_env.db.ro_pool)
                .await
                .unwrap();
                assert!(!queued);

                let response =
                    api.get_thread(&project.thread_id, MOD_USER_PAT).await;
                assert_status!(&response, StatusCode::OK);
                let thread: serde_json::Value =
                    test::read_body_json(response).await;
                assert!(!thread["messages"]
                    .as_array().unwrap().iter()
                    .any(|message| message["body"]["type"] == "auto_approval"));
                let facets = thread["issues"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|issue| issue["facets"].as_array().unwrap())
                    .collect::<Vec<_>>();
                assert_eq!(facets.len(), 3);
                for facet in facets {
                    assert_eq!(facet["verdict"], "resolved");
                    assert_eq!(facet["user_addressed"], false);
                    assert_eq!(facet["moderator_verified"], false);
                }

                let response = api
                    .get_user_notifications(USER_USER_ID, USER_USER_PAT)
                    .await;
                assert_status!(&response, StatusCode::OK);
                let notifications_after: Vec<serde_json::Value> =
                    test::read_body_json(response).await;
                let new_notifications = notifications_after
                    .iter()
                    .filter(|notification| {
                        !notifications_before
                            .iter()
                            .any(|before| before["id"] == notification["id"])
                    })
                    .collect::<Vec<_>>();
                assert!(new_notifications.iter().all(|notification| notification["body"]["type"] != "project_status_approved"));
                let stored_notifications_after = DBNotification::get_all_user(
                    DBUserId(USER_USER_ID_PARSED),
                    &**test_env.db.ro_pool,
                )
                .await
                .unwrap();
                let new_stored_notifications = stored_notifications_after
                    .iter()
                    .filter(|notification| {
                        !stored_notifications_before
                            .iter()
                            .any(|before| before.id == notification.id)
                    })
                    .collect::<Vec<_>>();
                assert!(new_stored_notifications.iter().all(|notification| {
                    serde_json::to_value(&notification.body).unwrap()["type"] != "project_status_approved"
                }));

                if old_status != LegacyProjectStatus::Processing {
                    return;
                }
                let response = api
                    .call(
                        test::TestRequest::post()
                            .uri(&format!(
                                "/_internal/moderation/tech-review/submit/{}",
                                project.project_id
                            ))
                            .append_pat(MOD_USER_PAT)
                            .set_json(json!({ "verdict": "safe" }))
                            .to_request(),
                    )
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);
                let response =
                    api.get_thread(&project.thread_id, MOD_USER_PAT).await;
                assert_status!(&response, StatusCode::OK);
                let thread: serde_json::Value =
                    test::read_body_json(response).await;
                assert_eq!(
                    thread["messages"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|message| message["body"]["type"]
                            == "auto_approval")
                        .count(),
                    0
                );
                let response = api
                    .get_user_notifications(USER_USER_ID, USER_USER_PAT)
                    .await;
                assert_status!(&response, StatusCode::OK);
                let notifications_repeated: Vec<serde_json::Value> =
                    test::read_body_json(response).await;
                assert_eq!(notifications_repeated, notifications_after);
                let stored_notifications_repeated =
                    DBNotification::get_all_user(
                        DBUserId(USER_USER_ID_PARSED),
                        &**test_env.db.ro_pool,
                    )
                    .await
                    .unwrap();
                assert_eq!(
                    stored_notifications_repeated.len(),
                    stored_notifications_after.len(),
                );
            },
        )
        .await;
    }
}

#[actix_rt::test]
async fn test_safe_technical_review_submit_requires_valid_project_and_exit() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            let api = &test_env.api;
            let project = &test_env.dummy.project_alpha;
            let description = api
                .get_project_deserialized(&project.project_id, MOD_USER_PAT)
                .await
                .description;
            queue_project_for_technical_review(
				&test_env,
				json!({ "in_review": true, "description": "" }),
				vec![vec![
					json!({ "type": "remove_tags", "value": { "tags": ["magic"] } }),
				]],
			)
			.await;
            let response = api
                .call(
                    test::TestRequest::get()
                        .uri(&format!(
                            "/v3/project/{}/validate",
                            project.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::OK);
            let validation: serde_json::Value =
                test::read_body_json(response).await;
            assert!(validation["nags"].as_array().unwrap().iter().any(|nag| {
                nag["kind"] == "add_description"
                    && nag["severity"] == "required"
            }));

            let response = api
                .call(
                    test::TestRequest::post()
                        .uri(&format!(
                            "/_internal/moderation/tech-review/submit/{}",
                            project.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .set_json(json!({ "verdict": "safe" }))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            assert_no_technical_review_auto_approval(
                &test_env,
                LegacyProjectStatus::Processing,
                &["resolved"],
            )
            .await;

            let response = api
                .edit_project(
                    &project.project_id,
                    json!({ "description": description }),
                    ADMIN_USER_PAT,
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            let response = api
                .call(
                    test::TestRequest::get()
                        .uri(&format!(
                            "/v3/project/{}/validate",
                            project.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::OK);
            let validation: serde_json::Value =
                test::read_body_json(response).await;
            assert!(
                validation["nags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|nag| nag["severity"] != "required")
            );
            assert_no_technical_review_auto_approval(
                &test_env,
                LegacyProjectStatus::Processing,
                &["resolved"],
            )
            .await;
            let response = api
                .get_user_notifications(USER_USER_ID, USER_USER_PAT)
                .await;
            assert_status!(&response, StatusCode::OK);
            let notifications_before: serde_json::Value =
                test::read_body_json(response).await;

            let response = api
                .call(
                    test::TestRequest::post()
                        .uri(&format!(
                            "/_internal/moderation/tech-review/submit/{}",
                            project.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .set_json(json!({ "verdict": "safe" }))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            assert_no_technical_review_auto_approval(
                &test_env,
                LegacyProjectStatus::Processing,
                &["resolved"],
            )
            .await;
            let response = api
                .get_user_notifications(USER_USER_ID, USER_USER_PAT)
                .await;
            assert_status!(&response, StatusCode::OK);
            let notifications_after: serde_json::Value =
                test::read_body_json(response).await;
            assert_eq!(notifications_after, notifications_before);
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_safe_technical_review_exit_requires_every_facet_resolved() {
    for same_issue in [true, false] {
        with_test_environment(
            None,
            move |test_env: TestEnvironment<ApiV3>| async move {
                let project_id = &test_env.dummy.project_alpha.project_id;
                let resolved = json!({
                    "type": "remove_tags", "value": { "tags": ["magic"] },
                });
                let open = json!({ "type": "mark_addressed" });
                let issues = if same_issue {
                    vec![vec![resolved, open]]
                } else {
                    vec![vec![resolved], vec![open]]
                };
                queue_project_for_technical_review(
                    &test_env,
                    json!({ "in_review": true }),
                    issues,
                )
                .await;
                let response = test_env
					.api
					.call(
						test::TestRequest::post()
							.uri(&format!(
								"/_internal/moderation/tech-review/submit/{project_id}",
							))
							.append_pat(MOD_USER_PAT)
							.set_json(json!({ "verdict": "safe" }))
							.to_request(),
					)
					.await;
                assert_status!(&response, StatusCode::NO_CONTENT);
                let verdicts: &[&str] = if same_issue {
                    &["open"]
                } else {
                    &["resolved", "open"]
                };
                assert_no_technical_review_auto_approval(
                    &test_env,
                    LegacyProjectStatus::Processing,
                    verdicts,
                )
                .await;
            },
        )
        .await;
    }
}

#[actix_rt::test]
async fn test_safe_technical_review_exit_requires_at_least_one_issue() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            queue_project_for_technical_review(
                &test_env,
                json!({ "in_review": true }),
                vec![],
            )
            .await;
            let response = test_env
                .api
                .call(
                    test::TestRequest::post()
                        .uri(&format!(
                            "/_internal/moderation/tech-review/submit/{}",
                            test_env.dummy.project_alpha.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .set_json(json!({ "verdict": "safe" }))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            assert_no_technical_review_auto_approval(
                &test_env,
                LegacyProjectStatus::Processing,
                &[],
            )
            .await;
        },
    )
    .await;
}

#[actix_rt::test]
async fn test_safe_technical_review_exit_requires_processing_status() {
    for status in [
        LegacyProjectStatus::Draft,
        LegacyProjectStatus::Rejected,
        LegacyProjectStatus::Withheld,
    ] {
        with_test_environment(
            None,
            move |test_env: TestEnvironment<ApiV3>| async move {
                let patch = if status == LegacyProjectStatus::Draft {
                    reset_project_to_draft(
                        &test_env.db,
                        test_env.dummy.project_alpha.project_id_parsed,
                    )
                    .await
                    .unwrap();
                    json!({ "in_review": false })
                } else {
                    json!({ "in_review": false, "review_outcome": status.as_str() })
                };
                queue_project_for_technical_review(
					&test_env,
					patch,
					vec![vec![
						json!({ "type": "remove_tags", "value": { "tags": ["magic"] } }),
					]],
				)
				.await;
                let response = test_env
                    .api
                    .call(
                        test::TestRequest::post()
                            .uri(&format!(
                                "/_internal/moderation/tech-review/submit/{}",
                                test_env.dummy.project_alpha.project_id
                            ))
                            .append_pat(MOD_USER_PAT)
                            .set_json(json!({ "verdict": "safe" }))
                            .to_request(),
                    )
                    .await;
                assert_status!(&response, StatusCode::NO_CONTENT);
                assert_no_technical_review_auto_approval(
                    &test_env,
                    status,
                    &["resolved"],
                )
                .await;
            },
        )
        .await;
    }
}

#[actix_rt::test]
async fn test_unsafe_technical_review_exit_rejects_resolved_project() {
    with_test_environment(
        None,
        |test_env: TestEnvironment<ApiV3>| async move {
            queue_project_for_technical_review(
				&test_env,
				json!({ "in_review": true, "visibility": "unlisted" }),
				vec![vec![
					json!({ "type": "remove_tags", "value": { "tags": ["magic"] } }),
				]],
			)
			.await;
            let response = test_env
                .api
                .call(
                    test::TestRequest::post()
                        .uri(&format!(
                            "/_internal/moderation/tech-review/submit/{}",
                            test_env.dummy.project_alpha.project_id
                        ))
                        .append_pat(MOD_USER_PAT)
                        .set_json(json!({ "verdict": "unsafe" }))
                        .to_request(),
                )
                .await;
            assert_status!(&response, StatusCode::NO_CONTENT);
            assert_no_technical_review_auto_approval(
                &test_env,
                LegacyProjectStatus::Rejected,
                &["resolved"],
            )
            .await;
        },
    )
    .await;
}
