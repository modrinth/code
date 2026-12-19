use super::control::InstallControl;
use super::model::{
    InstallErrorView, InstallJobEventKind, InstallJobKind, InstallJobSnapshot,
    InstallJobState, InstallJobStatus, InstallRequest,
};
use crate::ErrorKind;
use anyhow::{Context, bail};
use chrono::{DateTime, TimeZone, Utc};
use parking_lot::Mutex;
use sqlx::{Sqlite, SqliteExecutor, SqlitePool, Transaction};
use std::collections::HashMap;
use std::sync::LazyLock;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct InstallJobRecord {
    pub id: Uuid,
    pub instance_id: Option<String>,
    pub kind: InstallJobKind,
    pub status: InstallJobStatus,
    pub state: InstallJobState,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
    pub finished: Option<DateTime<Utc>>,
    pub dismissed: bool,
}

#[derive(Debug)]
struct InstallJobRow {
    pub id: String,
    pub instance_id: Option<String>,
    pub kind: String,
    pub status: String,
    pub state: String,
    pub created: i64,
    pub modified: i64,
    pub finished: Option<i64>,
    pub dismissed: i64,
}

impl InstallJobRecord {
    pub(super) async fn cancel_for_instance_deletion(
        &mut self,
        pool: &SqlitePool,
    ) -> crate::Result<Option<Self>> {
        let phase = self.state.progress.phase;
        self.state.error = Some(InstallErrorView::from_message(
            "canceled",
            phase,
            "Install canceled because the instance was deleted",
        ));
        self.state
            .record_event(InstallJobEventKind::JobCanceled { phase });
        finish_active(self.id, InstallJobStatus::Canceled, &self.state, pool)
            .await
    }

    pub(crate) fn needs_recovery(&self) -> bool {
        self.instance_id.is_some()
            && matches!(
                self.status,
                InstallJobStatus::Failed | InstallJobStatus::Interrupted
            )
            && self.state.rollback_error.is_some()
    }

    /// Active jobs report their live progress, which can be newer than the stored one.
    pub fn snapshot(&self) -> InstallJobSnapshot {
        if self.status.is_finished() {
            return self.stored_snapshot();
        }
        let mut snapshot = LIVE_JOBS
            .lock()
            .get(&self.id)
            .cloned()
            .unwrap_or_else(|| self.stored_snapshot());
        super::control::set_controls(self.id, &mut snapshot);
        snapshot
    }

    pub(super) fn emit(&self) -> InstallJobSnapshot {
        if self.status.is_finished() {
            let snapshot = self.stored_snapshot();
            super::events::emit_install_job(&snapshot);
            return snapshot;
        }
        emit_live_job(self.id).unwrap_or_else(|| self.stored_snapshot())
    }

    fn stored_snapshot(&self) -> InstallJobSnapshot {
        InstallJobSnapshot {
            content_count: self.state.content_count,
            job_id: self.id.to_string(),
            instance_id: self.instance_id.clone(),
            kind: self.kind,
            status: self.status,
            paused: false,
            canceling: false,
            can_pause: false,
            can_cancel: false,
            target: self.state.target.clone(),
            phase: self.state.progress.phase,
            progress: self.state.progress.progress.clone(),
            details: self.state.progress.details.clone(),
            display: self.state.display.clone(),
            error: self.state.error.clone(),
            rollback_error: self.state.rollback_error.clone(),
            created: self.created.to_rfc3339(),
            modified: self.modified.to_rfc3339(),
            finished: self.finished.map(|finished| finished.to_rfc3339()),
        }
    }
}

/// Only committed state and worker progress can update the live snapshot.
static LIVE_JOBS: LazyLock<Mutex<HashMap<Uuid, InstallJobSnapshot>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn track_live_job(record: &InstallJobRecord) {
    if record.status.is_finished() {
        LIVE_JOBS.lock().remove(&record.id);
    } else {
        LIVE_JOBS.lock().insert(record.id, record.stored_snapshot());
    }
}

/// Keep the live snapshot locked through the synchronous send so a newer
/// control or progress event cannot overtake it.
pub(super) fn emit_live_job(id: Uuid) -> Option<InstallJobSnapshot> {
    let jobs = LIVE_JOBS.lock();
    Some(emit_live_snapshot(id, jobs.get(&id)?))
}

fn emit_live_snapshot(
    id: Uuid,
    job: &InstallJobSnapshot,
) -> InstallJobSnapshot {
    let mut snapshot = job.clone();
    super::control::set_controls(id, &mut snapshot);
    super::events::emit_install_job(&snapshot);
    snapshot
}

pub(super) fn update_live_progress(id: Uuid, state: &InstallJobState) -> bool {
    let mut jobs = LIVE_JOBS.lock();
    let Some(job) = jobs.get_mut(&id) else {
        return false;
    };
    job.phase = state.progress.phase;
    job.progress.clone_from(&state.progress.progress);
    job.details.clone_from(&state.progress.details);
    emit_live_snapshot(id, job);
    true
}

pub async fn insert(
    id: Uuid,
    request: &InstallRequest,
    state: &InstallJobState,
    status: InstallJobStatus,
    pool: &SqlitePool,
) -> crate::Result<InstallJobRecord> {
    let now = Utc::now();
    let kind = request.kind();
    let json = serde_json::to_string(state)?;
    let request_json = serde_json::to_string(request)?;
    let status_value = status.as_str();
    let kind_value = kind.as_str();
    let instance_id = state.instance_id();
    let id_value = id.to_string();
    let created = now.timestamp();
    let modified = created;

    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    sqlx::query!(
        "
		INSERT INTO install_jobs (
			id, instance_id, kind, status, state, created, modified, finished, dismissed
		)
		VALUES (?, ?, ?, ?, ?, ?, ?, NULL, 0)
		",
        id_value,
        instance_id,
        kind_value,
        status_value,
        json,
        created,
        modified,
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        "
		INSERT INTO install_job_requests (job_id, request)
		VALUES (?, ?)
		",
        id_value,
        request_json,
    )
    .execute(&mut *transaction)
    .await?;
    commit_job(id, transaction).await
}

/// The request a job was started with. Jobs that succeeded or were canceled
/// no longer have one, since they cannot be retried.
pub async fn get_request(
    id: Uuid,
    pool: &SqlitePool,
) -> crate::Result<Option<InstallRequest>> {
    let id = id.to_string();
    let request = sqlx::query_scalar!(
        "
		SELECT json(request) AS \"request!: String\"
		FROM install_job_requests
		WHERE job_id = ?
		",
        id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(request
        .map(|request| serde_json::from_str(&request))
        .transpose()?)
}

pub async fn get_required_request(
    id: Uuid,
    pool: &SqlitePool,
) -> crate::Result<InstallRequest> {
    get_request(id, pool).await?.ok_or(
        ErrorKind::InputError(format!(
            "install job {id} no longer has its request"
        ))
        .into(),
    )
}

/// Commit the job and its request together before updating live progress.
async fn commit_job(
    id: Uuid,
    mut transaction: Transaction<'_, Sqlite>,
) -> crate::Result<InstallJobRecord> {
    let record = get_required(id, &mut *transaction).await?;
    if matches!(
        record.status,
        InstallJobStatus::Succeeded | InstallJobStatus::Canceled
    ) {
        let id = id.to_string();
        sqlx::query!(
            "
		DELETE FROM install_job_requests
		WHERE job_id = ?
		",
            id,
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    track_live_job(&record);
    Ok(record)
}

pub async fn get(
    id: Uuid,
    exec: impl SqliteExecutor<'_>,
) -> crate::Result<Option<InstallJobRecord>> {
    let id = id.to_string();
    let row = sqlx::query_as!(
        InstallJobRow,
        "
		SELECT
			id AS \"id!: String\",
			instance_id,
			kind AS \"kind!: String\",
			status AS \"status!: String\",
			json(state) AS \"state!: String\",
			created AS \"created!: i64\",
			modified AS \"modified!: i64\",
			finished,
			dismissed AS \"dismissed!: i64\"
		FROM install_jobs
		WHERE id = ?
		",
        id,
    )
    .fetch_optional(exec)
    .await?;

    row.map(row_to_record).transpose()
}

pub async fn list(
    include_finished: bool,
    pool: &SqlitePool,
) -> crate::Result<Vec<InstallJobRecord>> {
    Ok(deserialize_rows(list_rows(pool).await?)
        .into_iter()
        .filter(|job| {
            job.needs_recovery()
                || !job.status.is_finished()
                || (!job.dismissed
                    && (include_finished
                        || matches!(
                            job.status,
                            InstallJobStatus::Failed
                                | InstallJobStatus::Interrupted
                        )))
        })
        .collect())
}

pub(crate) async fn list_all(
    pool: &SqlitePool,
) -> crate::Result<Vec<InstallJobRecord>> {
    list_rows(pool)
        .await?
        .into_iter()
        .map(row_to_record)
        .collect()
}

async fn list_rows(pool: &SqlitePool) -> crate::Result<Vec<InstallJobRow>> {
    let rows = sqlx::query_as!(
        InstallJobRow,
        "
		SELECT
			id AS \"id!: String\",
			instance_id,
			kind AS \"kind!: String\",
			status AS \"status!: String\",
			json(state) AS \"state!: String\",
			created AS \"created!: i64\",
			modified AS \"modified!: i64\",
			finished,
			dismissed AS \"dismissed!: i64\"
		FROM install_jobs
		ORDER BY created ASC
		"
    )
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub(crate) async fn ensure_no_pending_recovery(
    instance_id: &str,
    except_job: Option<Uuid>,
    pool: &SqlitePool,
) -> crate::Result<()> {
    let except_job = except_job.map(|id| id.to_string());
    let pending = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM install_jobs
            WHERE instance_id = ? AND id IS NOT ?
                AND status IN ('failed', 'interrupted')
                AND json_extract(state, '$.rollback_error') IS NOT NULL
        ) AS "pending!: bool"
        "#,
        instance_id,
        except_job,
    )
    .fetch_one(pool)
    .await?;
    if pending {
        bail!(ErrorKind::InputError(
            "retry the failed installation to recover this instance before changing its content"
                .to_string(),
        ));
    }
    Ok(())
}

pub async fn list_interrupted_candidates(
    pool: &SqlitePool,
) -> crate::Result<Vec<InstallJobRecord>> {
    let rows = sqlx::query_as!(
        InstallJobRow,
        "
		SELECT
			id AS \"id!: String\",
			instance_id,
			kind AS \"kind!: String\",
			status AS \"status!: String\",
			json(state) AS \"state!: String\",
			created AS \"created!: i64\",
			modified AS \"modified!: i64\",
			finished,
			dismissed AS \"dismissed!: i64\"
		FROM install_jobs
		WHERE status IN ('queued', 'running')
		ORDER BY created ASC
		",
    )
    .fetch_all(pool)
    .await?;

    Ok(deserialize_rows(rows))
}

pub async fn list_active_for_instance(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<Vec<InstallJobRecord>> {
    let rows = sqlx::query_as!(
        InstallJobRow,
        r#"
        SELECT id AS "id!: String", instance_id, kind AS "kind!: String",
               status AS "status!: String", json(state) AS "state!: String",
               created AS "created!: i64", modified AS "modified!: i64",
               finished, dismissed AS "dismissed!: i64"
        FROM install_jobs
        WHERE instance_id = ? AND status IN ('queued', 'running')
        ORDER BY created ASC
        "#,
        instance_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(deserialize_rows(rows))
}

/// Publish the new instance and its rollback target in the same transaction.
pub(crate) async fn attach_created_instance(
    control: &InstallControl,
    instance_id: &str,
    tx: &mut Transaction<'_, Sqlite>,
) -> crate::Result<()> {
    control.set_instance(instance_id.to_owned())?;
    let id = control.job_id.to_string();
    let result = sqlx::query!(
        "UPDATE install_jobs
         SET instance_id = $1,
             state = json_set(state, '$.target.instance_id', $1, '$.cleanup.instance_id', $1)
         WHERE id = $2 AND status = 'queued' AND instance_id IS NULL",
        instance_id, id,
    ).execute(&mut **tx).await?;
    if result.rows_affected() != 1 {
        bail!(ErrorKind::InputError(
            "install job is no longer queued".into()
        ));
    }
    Ok(())
}

pub async fn update_state(
    id: Uuid,
    state: &InstallJobState,
    pool: &SqlitePool,
) -> crate::Result<InstallJobRecord> {
    let now = Utc::now();
    let json = serde_json::to_string(state)?;
    let instance_id = state.instance_id();
    let id_value = id.to_string();
    let modified = now.timestamp();

    let result = sqlx::query(
        "
		UPDATE install_jobs
		SET
			instance_id = (SELECT id FROM instances WHERE id = ?),
			state = ?,
			modified = ?,
			support_paste_url = NULL
		WHERE id = ? AND status IN ('queued', 'running')
		",
    )
    .bind(instance_id)
    .bind(json)
    .bind(modified)
    .bind(id_value)
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        bail!(ErrorKind::InputError(format!(
            "install job {id} is no longer active"
        )));
    }

    let record = get_required(id, pool).await?;
    track_live_job(&record);
    Ok(record)
}

pub async fn update_status(
    id: Uuid,
    expected: Option<InstallJobStatus>,
    status: InstallJobStatus,
    state: &InstallJobState,
    pool: &SqlitePool,
) -> crate::Result<Option<InstallJobRecord>> {
    let now = Utc::now().timestamp();
    let finished = status.is_finished().then_some(now);
    let json = serde_json::to_string(state)?;
    let status = status.as_str();
    let expected = expected.map(InstallJobStatus::as_str);
    let instance_id = state.instance_id();
    let id_value = id.to_string();

    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    let result = sqlx::query!(
        "
        UPDATE install_jobs
        SET instance_id = ?, status = ?, state = ?, modified = ?,
            finished = ?, support_paste_url = NULL
        WHERE id = ? AND (? IS NULL OR status = ?)
        ",
        instance_id,
        status,
        json,
        now,
        finished,
        id_value,
        expected,
        expected,
    )
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() == 0 {
        return Ok(None);
    }

    commit_job(id, transaction).await.map(Some)
}

pub async fn finish_active(
    id: Uuid,
    status: InstallJobStatus,
    state: &InstallJobState,
    pool: &SqlitePool,
) -> crate::Result<Option<InstallJobRecord>> {
    let now = Utc::now();
    let finished = now.timestamp();
    let json = serde_json::to_string(state)?;
    let status_value = status.as_str();
    let instance_id = state.instance_id();
    let id_value = id.to_string();
    let modified = finished;

    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    let result = sqlx::query(
        "
		UPDATE install_jobs
		SET
			instance_id = (SELECT id FROM instances WHERE id = ?),
			status = ?,
			state = ?,
			modified = ?,
			finished = ?,
			support_paste_url = NULL
		WHERE id = ? AND status IN ('queued', 'running')
		",
    )
    .bind(instance_id)
    .bind(status_value)
    .bind(json)
    .bind(modified)
    .bind(finished)
    .bind(id_value)
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() == 0 {
        return Ok(None);
    }

    commit_job(id, transaction).await.map(Some)
}

pub async fn complete_success(
    id: Uuid,
    state: &InstallJobState,
    pool: &SqlitePool,
) -> crate::Result<Option<InstallJobRecord>> {
    let instance_id = state.require_instance_id()?;
    let now = Utc::now().timestamp();
    let json = serde_json::to_string(state)?;
    let id_value = id.to_string();
    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;

    let job_result = sqlx::query(
        "
		UPDATE install_jobs
		SET
			instance_id = (SELECT id FROM instances WHERE id = ?),
			status = 'succeeded',
			state = ?,
			modified = ?,
			finished = ?,
			support_paste_url = NULL
		WHERE id = ? AND status = 'running'
		",
    )
    .bind(instance_id)
    .bind(json)
    .bind(now)
    .bind(now)
    .bind(id_value)
    .execute(&mut *transaction)
    .await?;

    if job_result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(None);
    }

    let instance_result = sqlx::query(
        "
		UPDATE instances
		SET install_stage = 'installed', modified = ?
		WHERE id = ?
		",
    )
    .bind(now)
    .bind(instance_id)
    .execute(&mut *transaction)
    .await?;

    if instance_result.rows_affected() == 0 {
        transaction.rollback().await?;
        bail!(ErrorKind::InputError(format!(
            "unknown instance {instance_id}"
        )));
    }

    let record = commit_job(id, transaction).await?;
    crate::api::instance::queue_game_locale_index();
    Ok(Some(record))
}

pub async fn dismiss(id: Uuid, pool: &SqlitePool) -> crate::Result<()> {
    let job = get_required(id, pool).await?;
    if job.instance_id.is_some() && job.needs_recovery() {
        bail!(ErrorKind::InputError(
            "recover or delete this instance before dismissing its failed installation"
                .to_string(),
        ));
    }
    let id = id.to_string();
    let modified = Utc::now().timestamp();
    sqlx::query!(
        "
		UPDATE install_jobs
		SET dismissed = 1, modified = ?
		WHERE id = ?
		",
        modified,
        id,
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_support_paste_url(
    id: Uuid,
    pool: &SqlitePool,
) -> crate::Result<Option<String>> {
    let id = id.to_string();
    let url = sqlx::query_scalar!(
        "
		SELECT support_paste_url
		FROM install_jobs
		WHERE id = ? AND status NOT IN ('queued', 'running')
		",
        id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(url.flatten())
}

pub async fn set_support_paste_url(
    id: Uuid,
    url: &str,
    finished_modified: i64,
    pool: &SqlitePool,
) -> crate::Result<()> {
    let id = id.to_string();
    sqlx::query!(
        "
		UPDATE install_jobs
		SET support_paste_url = ?
		WHERE id = ? AND modified = ? AND status NOT IN ('queued', 'running')
		",
        url,
        id,
        finished_modified,
    )
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_required(
    id: Uuid,
    exec: impl SqliteExecutor<'_>,
) -> crate::Result<InstallJobRecord> {
    get(id, exec).await?.ok_or(
        ErrorKind::InputError(format!("unknown install job {id}")).into(),
    )
}

fn row_to_record(row: InstallJobRow) -> crate::Result<InstallJobRecord> {
    Ok(InstallJobRecord {
        id: Uuid::parse_str(&row.id).context(ErrorKind::InputError(
            format!("invalid install job id {}", row.id),
        ))?,
        instance_id: row.instance_id,
        kind: InstallJobKind::from_stored_str(&row.kind),
        status: InstallJobStatus::from_stored_str(&row.status),
        state: serde_json::from_str(&row.state)?,
        created: timestamp(row.created),
        modified: timestamp(row.modified),
        finished: row.finished.and_then(optional_timestamp),
        dismissed: row.dismissed != 0,
    })
}

fn deserialize_rows(rows: Vec<InstallJobRow>) -> Vec<InstallJobRecord> {
    rows.into_iter()
        .filter_map(|row| {
            let id = row.id.clone();
            match row_to_record(row) {
                Ok(record) => Some(record),
                Err(error) => {
                    tracing::error!(
                        "Failed to deserialize install job {id}: {error}"
                    );
                    None
                }
            }
        })
        .collect()
}

fn timestamp(value: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(value, 0)
        .single()
        .unwrap_or_else(Utc::now)
}

fn optional_timestamp(value: i64) -> Option<DateTime<Utc>> {
    Utc.timestamp_opt(value, 0).single()
}
