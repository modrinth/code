use super::ids::{
    DBThreadId, DBThreadIssueFacetId, DBThreadIssueId, DBUserId,
    generate_many_thread_issue_facet_ids, generate_thread_issue_id,
};
use crate::database::PgTransaction;
use crate::models::thread_issues::{
    NewThreadIssue, ThreadIssueContext, ThreadIssueFacet, ThreadIssueTarget,
    ThreadIssueVerdict,
};
use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;

pub struct ThreadIssueBuilder {
    pub facets: Vec<ThreadIssueTarget>,
    pub why: serde_json::Value,
}

impl From<NewThreadIssue> for ThreadIssueBuilder {
    fn from(issue: NewThreadIssue) -> Self {
        Self {
            facets: issue.facets.into_iter().map(|facet| facet.what).collect(),
            why: issue.why,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DBThreadIssue {
    pub id: DBThreadIssueId,
    pub thread_id: DBThreadId,
    /// `None` for issues applied automatically, such as by project flag rules.
    pub created_by: Option<DBUserId>,
    pub why: serde_json::Value,
    pub facets: Vec<ThreadIssueFacet>,
    pub verdict: ThreadIssueVerdict,
    pub created_at: DateTime<Utc>,
}

impl DBThreadIssue {
    pub async fn get_many_for_threads<'a, E>(
        thread_ids: &[DBThreadId],
        exec: E,
    ) -> Result<Vec<Self>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        if thread_ids.is_empty() {
            return Ok(Vec::new());
        }

        let thread_ids = thread_ids.iter().map(|id| id.0).collect::<Vec<_>>();
        let rows = sqlx::query!(
            r#"
            SELECT
                issue.id,
                issue.thread_id,
                issue.created_by,
                issue.why,
                facet.user_addressed,
                facet.moderator_verified,
                issue.created_at,
                facet.id AS "facet_id!",
                facet.what AS "what: Json<ThreadIssueTarget>",
                facet.verdict
            FROM threads_issues issue
            INNER JOIN threads_issue_facets facet
                ON facet.issue_id = issue.id
            WHERE issue.thread_id = ANY($1)
            ORDER BY issue.created_at, issue.id, facet.id
            "#,
            &thread_ids,
        )
        .fetch_all(exec)
        .await
        .context("fetching thread issues")?;

        let mut issues = Vec::<Self>::new();
        for row in rows {
            let facet_verdict =
                parse_verdict(row.id, row.facet_id, &row.verdict)?;
            let what = row.what.0;

            if issues.last().is_none_or(|issue| issue.id.0 != row.id) {
                issues.push(Self {
                    id: DBThreadIssueId(row.id),
                    thread_id: DBThreadId(row.thread_id),
                    created_by: row.created_by.map(DBUserId),
                    why: row.why,
                    facets: Vec::new(),
                    verdict: ThreadIssueVerdict::Open,
                    created_at: row.created_at,
                });
            }

            issues
                .last_mut()
                .expect("thread issue was inserted above")
                .facets
                .push(ThreadIssueFacet {
                    id: DBThreadIssueFacetId(row.facet_id).into(),
                    what,
                    user_addressed: row.user_addressed,
                    moderator_verified: row.moderator_verified,
                    verdict: facet_verdict,
                });
        }

        for issue in &mut issues {
            issue.verdict = ThreadIssueVerdict::from_facets(&issue.facets);
        }

        Ok(issues)
    }

    pub async fn insert_many(
        thread_id: DBThreadId,
        created_by: Option<DBUserId>,
        issues: Vec<ThreadIssueBuilder>,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<Vec<DBThreadIssueId>> {
        if issues.iter().any(|issue| issue.facets.is_empty()) {
            return Err(anyhow!(
                "thread issues must contain at least one facet"
            ));
        }

        let mut ids = Vec::with_capacity(issues.len());
        for issue in issues {
            let id = generate_thread_issue_id(&mut *transaction)
                .await
                .context("generating thread issue ID")?;

            sqlx::query!(
                r#"
                INSERT INTO threads_issues (
                    id,
                    thread_id,
                    created_by,
                    why
                )
                VALUES ($1, $2, $3, $4)
                "#,
                id as DBThreadIssueId,
                thread_id as DBThreadId,
                created_by.map(|id| id.0),
                issue.why,
            )
            .execute(&mut *transaction)
            .await
            .context("inserting thread issue")?;

            let facet_ids = generate_many_thread_issue_facet_ids(
                issue.facets.len(),
                &mut *transaction,
            )
            .await
            .context("generating thread issue facet IDs")?;
            let facet_ids = facet_ids.iter().map(|id| id.0).collect::<Vec<_>>();
            let whats = issue
                .facets
                .into_iter()
                .map(serde_json::to_value)
                .collect::<std::result::Result<Vec<_>, _>>()
                .context("serializing thread issue facets")?;
            let verdicts = facet_ids
                .iter()
                .map(|_| ThreadIssueVerdict::Open.as_str().to_string())
                .collect::<Vec<_>>();

            sqlx::query!(
                r#"
                INSERT INTO threads_issue_facets (
                    id,
                    issue_id,
                    what,
                    verdict
                )
                SELECT facet_id, $1, what, verdict
                FROM UNNEST(
                    $2::int8[],
                    $3::jsonb[],
                    $4::varchar[]
                ) AS facet(facet_id, what, verdict)
                "#,
                id as DBThreadIssueId,
                &facet_ids,
                &whats,
                &verdicts,
            )
            .execute(&mut *transaction)
            .await
            .context("inserting thread issue facets")?;

            ids.push(id);
        }

        Ok(ids)
    }

    pub async fn update_facet_flags(
        id: DBThreadIssueFacetId,
        user_addressed: Option<bool>,
        moderator_verified: Option<bool>,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<bool> {
        let result = sqlx::query!(
            r#"
            UPDATE threads_issue_facets
            SET
                user_addressed = COALESCE($2, user_addressed),
                moderator_verified = COALESCE($3, moderator_verified),
                verdict = CASE WHEN $3 = TRUE THEN 'resolved' ELSE verdict END
            WHERE id = $1
            "#,
            id as DBThreadIssueFacetId,
            user_addressed,
            moderator_verified,
        )
        .execute(&mut *transaction)
        .await
        .context("updating thread issue facet")?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn verify_many_facets(
        ids: &[DBThreadIssueFacetId],
        transaction: &mut PgTransaction<'_>,
    ) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }

        let ids = ids.iter().map(|id| id.0).collect::<Vec<_>>();
        sqlx::query!(
            r#"
			UPDATE threads_issue_facets
			SET moderator_verified = TRUE, verdict = 'resolved'
			WHERE id = ANY($1::int8[])
			"#,
            &ids,
        )
        .execute(&mut *transaction)
        .await
        .context("verifying thread issue facets")?;

        Ok(())
    }

    pub async fn remove(
        id: DBThreadIssueId,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<bool> {
        let result = sqlx::query!(
            "DELETE FROM threads_issues WHERE id = $1",
            id as DBThreadIssueId,
        )
        .execute(&mut *transaction)
        .await
        .context("deleting thread issue")?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn sync_project_verdicts(
        context: &ThreadIssueContext<'_>,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<Vec<Self>> {
        let rows = sqlx::query!(
            r#"
            SELECT
                issue.id,
                issue.thread_id,
                issue.created_by,
                issue.why,
                facet.user_addressed,
                facet.moderator_verified,
                issue.created_at,
                facet.id AS "facet_id!",
                facet.what AS "what: Json<ThreadIssueTarget>",
                facet.verdict
            FROM threads_issues issue
            INNER JOIN threads_issue_facets facet
                ON facet.issue_id = issue.id
            WHERE issue.thread_id = $1
            ORDER BY issue.id, facet.id
            FOR UPDATE OF issue, facet
            "#,
            DBThreadId::from(context.project.thread_id) as DBThreadId,
        )
        .fetch_all(&mut *transaction)
        .await
        .context("locking project thread issues for verdict synchronization")?;

        let mut changed_ids = Vec::new();
        let mut changed_verdicts = Vec::new();
        let mut changed_user_addressed = Vec::new();
        let mut issues = Vec::<Self>::new();
        for row in rows {
            let stored_verdict =
                parse_verdict(row.id, row.facet_id, &row.verdict)?;
            let what = row.what.0;
            let mut user_addressed = row.user_addressed;
            let verdict =
                what.verdict(context, user_addressed, row.moderator_verified);

            if verdict == ThreadIssueVerdict::Open {
                user_addressed = false;
            }

            if verdict != stored_verdict || user_addressed != row.user_addressed
            {
                changed_ids.push(row.facet_id);
                changed_verdicts.push(verdict.as_str().to_string());
                changed_user_addressed.push(user_addressed);
            }

            if issues.last().is_none_or(|issue| issue.id.0 != row.id) {
                issues.push(Self {
                    id: DBThreadIssueId(row.id),
                    thread_id: DBThreadId(row.thread_id),
                    created_by: row.created_by.map(DBUserId),
                    why: row.why,
                    facets: Vec::new(),
                    verdict: ThreadIssueVerdict::Open,
                    created_at: row.created_at,
                });
            }

            issues
                .last_mut()
                .expect("thread issue was inserted above")
                .facets
                .push(ThreadIssueFacet {
                    id: DBThreadIssueFacetId(row.facet_id).into(),
                    what,
                    user_addressed,
                    moderator_verified: row.moderator_verified,
                    verdict,
                });
        }

        if !changed_ids.is_empty() {
            sqlx::query!(
                r#"
				UPDATE threads_issue_facets AS facet
				SET verdict = changed.verdict,
					user_addressed = changed.user_addressed
				FROM UNNEST(
					$1::int8[],
					$2::varchar[],
					$3::bool[]
				) AS changed(id, verdict, user_addressed)
				WHERE facet.id = changed.id
				"#,
                &changed_ids,
                &changed_verdicts,
                &changed_user_addressed,
            )
            .execute(&mut *transaction)
            .await
            .context("updating project thread issue facet verdicts")?;
        }

        for issue in &mut issues {
            issue.verdict = ThreadIssueVerdict::from_facets(&issue.facets);
        }

        Ok(issues)
    }
}

fn parse_verdict(
    issue_id: i64,
    facet_id: i64,
    verdict: &str,
) -> Result<ThreadIssueVerdict> {
    match verdict {
        "open" => Ok(ThreadIssueVerdict::Open),
        "addressed" => Ok(ThreadIssueVerdict::Addressed),
        "resolved" => Ok(ThreadIssueVerdict::Resolved),
        verdict => Err(anyhow!(
            "thread issue `{issue_id}` facet `{facet_id}` has invalid verdict `{verdict}`"
        )),
    }
}
