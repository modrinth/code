//! Maintains explicit project membership in the technical review queue.
//!
//! Queue membership is represented by a row in `delphi_tech_review_queue`.
//! Enter and exit thread messages are emitted only when an insert or delete
//! actually changes that membership, in the same transaction.

use itertools::Itertools;

use crate::{
    database::{
        PgTransaction,
        models::{DBProjectId, DBThreadId, thread_item::ThreadMessageBuilder},
    },
    models::threads::MessageBody,
    routes::ApiError,
    util::error::Context,
};

#[derive(Debug, Clone, Copy)]
pub enum TechReviewRemovalReason {
    RulesChanged,
    ScanCompleted,
    FileDeleted,
}

pub(crate) async fn lock_projects(
    project_ids: &[DBProjectId],
    txn: &mut PgTransaction<'_>,
) -> Result<(), ApiError> {
    sqlx::query!(
        r#"
		SELECT id
		FROM mods
		WHERE id = ANY($1::bigint[])
		ORDER BY id
		FOR NO KEY UPDATE
		"#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .fetch_all(&mut *txn)
    .await
    .internal_context("locking projects for technical review transitions")?;
    Ok(())
}

pub async fn add_projects(
    project_ids: &[DBProjectId],
    txn: &mut PgTransaction<'_>,
) -> Result<(), ApiError> {
    let project_ids = project_ids.iter().copied().unique().collect::<Vec<_>>();
    if project_ids.is_empty() {
        return Ok(());
    }

    lock_projects(&project_ids, txn).await?;

    let rows = sqlx::query!(
        r#"
        WITH inserted AS (
            INSERT INTO delphi_tech_review_queue (project_id)
            SELECT unnest($1::bigint[])
            ON CONFLICT (project_id) DO NOTHING
            RETURNING project_id
        )
        SELECT
            inserted.project_id AS "project_id!: DBProjectId",
            (
                SELECT thread.id
                FROM threads thread
                WHERE thread.mod_id = inserted.project_id
                ORDER BY thread.id
                LIMIT 1
            ) AS "thread_id!: DBThreadId"
        FROM inserted
        "#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .fetch_all(&mut *txn)
    .await
    .internal_context("failed to add projects to technical review queue")?;

    crate::workflow::project_flag::approve::clear_for_technical_review(
        &rows.iter().map(|row| row.project_id).collect::<Vec<_>>(),
        txn,
    )
    .await
    .internal_context(
        "clearing scheduled outcomes entering technical review",
    )?;

    for row in rows {
        ThreadMessageBuilder {
            author_id: None,
            body: MessageBody::TechReviewEntered,
            thread_id: row.thread_id,
            hide_identity: false,
        }
        .insert(txn)
        .await
        .internal_context("failed to add entering technical review message")?;
    }

    Ok(())
}

pub async fn remove_projects(
    project_ids: &[DBProjectId],
    reason: TechReviewRemovalReason,
    txn: &mut PgTransaction<'_>,
) -> Result<Vec<DBProjectId>, ApiError> {
    let project_ids = project_ids.iter().copied().unique().collect::<Vec<_>>();
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }

    lock_projects(&project_ids, txn).await?;

    let rows = sqlx::query!(
        r#"
        WITH removed AS (
            DELETE FROM delphi_tech_review_queue
            WHERE project_id = ANY($1::bigint[])
            RETURNING project_id
        )
        SELECT
            removed.project_id AS "project_id!: DBProjectId",
            (
                SELECT thread.id
                FROM threads thread
                WHERE thread.mod_id = removed.project_id
                ORDER BY thread.id
                LIMIT 1
            ) AS "thread_id!: DBThreadId"
        FROM removed
        "#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .fetch_all(&mut *txn)
    .await
    .internal_context(
        "failed to remove projects from technical review queue",
    )?;

    let removed_project_ids = rows.iter().map(|row| row.project_id).collect();

    let body = match reason {
        TechReviewRemovalReason::RulesChanged
        | TechReviewRemovalReason::ScanCompleted => {
            MessageBody::TechReviewExited
        }
        TechReviewRemovalReason::FileDeleted => {
            MessageBody::TechReviewExitFileDeleted
        }
    };

    for row in rows {
        ThreadMessageBuilder {
            author_id: None,
            body: body.clone(),
            thread_id: row.thread_id,
            hide_identity: false,
        }
        .insert(txn)
        .await
        .internal_context("failed to add exiting technical review message")?;
    }

    Ok(removed_project_ids)
}

pub async fn sync_projects(
    project_ids: &[DBProjectId],
    removal_reason: TechReviewRemovalReason,
    txn: &mut PgTransaction<'_>,
) -> Result<Vec<DBProjectId>, ApiError> {
    let project_ids = project_ids.iter().copied().unique().collect::<Vec<_>>();
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }

    lock_projects(&project_ids, txn).await?;

    let rows = sqlx::query!(
        r#"
        SELECT
            requested.project_id AS "project_id!: DBProjectId",
            EXISTS (
                SELECT 1
                FROM versions version
                INNER JOIN files file ON file.version_id = version.id
                INNER JOIN delphi_reports report ON report.file_id = file.id
                INNER JOIN delphi_report_issues issue ON issue.report_id = report.id
                INNER JOIN delphi_report_issue_details detail ON detail.issue_id = issue.id
                WHERE version.mod_id = requested.project_id
                    AND NOT EXISTS (
                        SELECT 1
                        FROM delphi_reports newer_report
                        WHERE newer_report.file_id = report.file_id
                            AND newer_report.delphi_version > report.delphi_version
                    )
            ) AS "has_details!",
            CASE WHEN EXISTS (
                SELECT 1
                FROM delphi_tech_review_queue queued
                WHERE queued.project_id = requested.project_id
            ) THEN FALSE
            ELSE EXISTS (
                SELECT 1
                FROM delphi_issue_details_with_statuses detail
                INNER JOIN delphi_report_issues issue ON issue.id = detail.issue_id
                INNER JOIN delphi_reports report ON report.id = issue.report_id
                WHERE detail.project_id = requested.project_id
                    AND detail.status IN ('pending', 'unsafe')
                    AND detail.severity != 'hidden'
                    AND NOT EXISTS (
                        SELECT 1
                        FROM delphi_reports newer_report
                        WHERE newer_report.file_id = report.file_id
                            AND newer_report.delphi_version > report.delphi_version
                    )
            ) END AS "needs_review!"
        FROM unnest($1::bigint[]) AS requested(project_id)
        "#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .fetch_all(&mut *txn)
    .await
    .internal_context(
        "failed to determine technical review queue membership",
    )?;

    add_projects(
        &rows
            .iter()
            .filter(|row| row.needs_review)
            .map(|row| row.project_id)
            .collect::<Vec<_>>(),
        txn,
    )
    .await?;

    remove_projects(
        &rows
            .into_iter()
            .filter(|row| !row.has_details)
            .map(|row| row.project_id)
            .collect::<Vec<_>>(),
        removal_reason,
        txn,
    )
    .await
}

pub async fn sync_projects_with_membership(
    project_ids: &[DBProjectId],
    removal_reason: TechReviewRemovalReason,
    txn: &mut PgTransaction<'_>,
) -> Result<Vec<DBProjectId>, ApiError> {
    sync_projects(project_ids, removal_reason, txn).await?;
    if project_ids.is_empty() {
        return Ok(Vec::new());
    }

    sqlx::query_scalar!(
        r#"
		SELECT project_id AS "project_id!: DBProjectId"
		FROM delphi_tech_review_queue
		WHERE project_id = ANY($1::bigint[])
		"#,
        &project_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
    )
    .fetch_all(&mut *txn)
    .await
    .internal_context("fetching synchronized technical review membership")
}
