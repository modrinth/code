use super::ids::*;
use crate::database::PgTransaction;
use crate::env::ENV;
use anyhow::{Context, Result};
use ariadne::ids::base62_impl::parse_base62;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use std::fmt::{Debug, Display};
use std::hash::Hash;
use xredis::RedisPool;

const SESSIONS_NAMESPACE: &str = "sessions:v4";
const SESSIONS_IDS_NAMESPACE: &str = "sessions_ids:v4";
const SESSIONS_USERS_NAMESPACE: &str = "sessions_users:v4";

pub struct SessionBuilder {
    pub session: String,
    pub user_id: DBUserId,

    pub os: Option<String>,
    pub platform: Option<String>,

    pub city: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub region_code: Option<String>,
    pub locale: Option<String>,

    pub ip: String,
    pub user_agent: String,

    pub created: Option<DateTime<Utc>>,

    // When None, database default of 14 days will be used
    pub expires: Option<DateTime<Utc>>,
    // When None, database default of 60 days will be used
    pub session_expires: Option<DateTime<Utc>>,
}

impl SessionBuilder {
    pub async fn insert(
        &self,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<DBSessionId> {
        let id = generate_session_id(transaction)
            .await
            .context("generating session id")?;

        sqlx::query!(
            "
            INSERT INTO sessions (
                id, session, user_id, os, platform,
                city, country, region, region_code, locale, ip, user_agent,
                expires, refresh_expires, created
            )
            VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10, $11, $12,
                $13, $14, COALESCE($15, NOW())
            )
            ",
            id as DBSessionId,
            self.session,
            self.user_id as DBUserId,
            self.os,
            self.platform,
            self.city,
            self.country,
            self.region,
            self.region_code,
            self.locale,
            self.ip,
            self.user_agent,
            self.expires
                .unwrap_or_else(|| Utc::now() + chrono::Duration::days(14)),
            self.session_expires
                .unwrap_or_else(|| Utc::now() + chrono::Duration::days(60)),
            self.created,
        )
        .execute(&mut *transaction)
        .await
        .context("inserting session")?;

        Ok(id)
    }
}

#[derive(Deserialize, Serialize)]
pub struct DBSession {
    pub id: DBSessionId,
    pub session: String,
    pub user_id: DBUserId,

    pub created: DateTime<Utc>,
    pub last_login: DateTime<Utc>,
    pub expires: DateTime<Utc>,
    pub refresh_expires: DateTime<Utc>,

    pub os: Option<String>,
    pub platform: Option<String>,
    pub user_agent: String,

    pub city: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub region_code: Option<String>,
    pub locale: Option<String>,
    pub ip: String,
}

impl DBSession {
    pub async fn get<
        'a,
        E,
        T: Display + Hash + Eq + PartialEq + Clone + Debug,
    >(
        id: T,
        exec: E,
        redis: &RedisPool,
    ) -> Result<Option<DBSession>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        Self::get_many(&[id], exec, redis)
            .await
            .map(|x| x.into_iter().next())
            .context("getting session")
    }

    pub async fn get_id<'a, 'b, E>(
        id: DBSessionId,
        executor: E,
        redis: &RedisPool,
    ) -> Result<Option<DBSession>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        DBSession::get_many(
            &[crate::models::ids::SessionId::from(id)],
            executor,
            redis,
        )
        .await
        .map(|x| x.into_iter().next())
        .context("getting session by id")
    }

    pub async fn get_many_ids<'a, E>(
        session_ids: &[DBSessionId],
        exec: E,
        redis: &RedisPool,
    ) -> Result<Vec<DBSession>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let ids = session_ids
            .iter()
            .map(|x| crate::models::ids::SessionId::from(*x))
            .collect::<Vec<_>>();
        DBSession::get_many(&ids, exec, redis)
            .await
            .context("getting sessions by id")
    }

    pub async fn get_many<
        'a,
        E,
        T: Display + Hash + Eq + PartialEq + Clone + Debug,
    >(
        session_strings: &[T],
        exec: E,
        redis: &RedisPool,
    ) -> Result<Vec<DBSession>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        use futures::TryStreamExt;

        let val = redis.get_cached_keys_with_slug(
            SESSIONS_NAMESPACE,
            SESSIONS_IDS_NAMESPACE,
            true,
            session_strings,
            |ids| async move {
                let session_ids: Vec<i64> = ids
                    .iter()
                    .filter_map(|x| parse_base62(&x.to_string()).ok())
                    .map(|x| x as i64)
                    .collect();
                let slugs = ids
                    .into_iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>();

                sqlx::query!(
                    "
                    SELECT id, user_id, session, created, last_login, expires, refresh_expires, os, platform,
                    city, country, region, region_code, locale, ip, user_agent
                    FROM sessions
                    WHERE id = ANY($1) OR session = ANY($2)
                    ORDER BY created DESC
                    ",
                    &session_ids,
                    &slugs,
                )
                    .fetch(exec)
                    .try_fold(DashMap::new(), |acc, x| {
                        let session = DBSession {
                            id: DBSessionId(x.id),
                            session: x.session.clone(),
                            user_id: DBUserId(x.user_id),
                            created: x.created,
                            last_login: x.last_login,
                            expires: x.expires,
                            refresh_expires: x.refresh_expires,
                            os: x.os,
                            platform: x.platform,
                            city: x.city,
                            country: x.country,
                            region: x.region,
                            region_code: x.region_code,
                            locale: x.locale,
                            ip: x.ip,
                            user_agent: x.user_agent,
                        };

                        acc.insert(x.id, (Some(x.session), session));

                        async move { Ok(acc) }
                    })
                    .await
            }).await
            .context("getting sessions from cache or database")?;

        Ok(val)
    }

    /// Cache-only lookup that never falls back to Postgres.
    pub async fn get_cached(
        session: &str,
        redis: &RedisPool,
    ) -> Result<Option<DBSession>> {
        redis
            .get_cached_keys_with_slug(
                SESSIONS_NAMESPACE,
                SESSIONS_IDS_NAMESPACE,
                true,
                &[session],
                |_| async {
                    anyhow::Ok(
                        DashMap::<i64, (Option<String>, DBSession)>::new(),
                    )
                },
            )
            .await
            .map(|x| x.into_iter().next())
            .context("getting cached session")
    }

    pub async fn get_user_sessions<'a, E>(
        user_id: DBUserId,
        exec: E,
        redis: &RedisPool,
    ) -> Result<Vec<DBSessionId>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        {
            let mut redis = redis
                .connect()
                .await
                .context("connecting to redis for user sessions")?;
            let key = redis.key().entity(SESSIONS_USERS_NAMESPACE, user_id.0);

            let res = redis
                .get_deserialized::<Vec<i64>>(&key)
                .await
                .context("getting cached user sessions")?;

            if let Some(res) = res {
                return Ok(res.into_iter().map(DBSessionId).collect());
            }
        }

        use futures::TryStreamExt;
        let db_sessions: Vec<DBSessionId> = sqlx::query!(
            "
                SELECT id
                FROM sessions
                WHERE user_id = $1
                ORDER BY created DESC
                ",
            user_id.0,
        )
        .fetch(exec)
        .map_ok(|x| DBSessionId(x.id))
        .try_collect::<Vec<DBSessionId>>()
        .await
        .context("fetching user sessions from database")?;

        let mut redis = redis
            .connect()
            .await
            .context("connecting to redis to cache user sessions")?;
        let key = redis.key().entity(SESSIONS_USERS_NAMESPACE, user_id.0);

        redis
            .set_serialized(
                &key,
                &db_sessions,
                Some(ENV.REDIS_SESSION_DEFAULT_EXPIRY),
            )
            .await
            .context("caching user sessions")?;

        Ok(db_sessions)
    }

    pub async fn clear_cache(
        clear_sessions: Vec<(
            Option<DBSessionId>,
            Option<String>,
            Option<DBUserId>,
        )>,
        redis: &RedisPool,
    ) -> Result<()> {
        let mut redis = redis
            .connect()
            .await
            .context("connecting to redis to clear session caches")?;

        if clear_sessions.is_empty() {
            return Ok(());
        }

        let keys = clear_sessions
            .into_iter()
            .flat_map(|(id, session, user_id)| {
                [
                    id.map(|id| redis.key().entity(SESSIONS_NAMESPACE, id.0)),
                    session.map(|session| {
                        redis.key().entity(SESSIONS_IDS_NAMESPACE, session)
                    }),
                    user_id.map(|user_id| {
                        redis.key().entity(SESSIONS_USERS_NAMESPACE, user_id.0)
                    }),
                ]
                .into_iter()
                .flatten()
            })
            .collect::<Vec<_>>();
        redis
            .delete_many(&keys)
            .await
            .context("clearing session caches")?;
        Ok(())
    }

    pub async fn remove(
        id: DBSessionId,
        transaction: &mut PgTransaction<'_>,
    ) -> std::result::Result<Option<()>, sqlx::error::Error> {
        let removed = sqlx::query!(
            "
            DELETE FROM sessions WHERE id = $1
            ",
            id as DBSessionId,
        )
        .execute(&mut *transaction)
        .await?
        .rows_affected()
            == 1;

        Ok(removed.then_some(()))
    }

    pub async fn remove_all_for_user(
        user_id: DBUserId,
        keep_session: Option<&str>,
        transaction: &mut PgTransaction<'_>,
    ) -> std::result::Result<Vec<(DBSessionId, String)>, sqlx::Error> {
        let sessions = sqlx::query!(
            "
            DELETE FROM sessions
            WHERE user_id = $1 AND session IS DISTINCT FROM $2
            RETURNING id, session
            ",
            user_id.0,
            keep_session,
        )
        .fetch(&mut *transaction)
        .map_ok(|x| (DBSessionId(x.id), x.session))
        .try_collect()
        .await?;

        Ok(sessions)
    }

    pub async fn clear_user_sessions_cache(
        user_id: DBUserId,
        sessions: Vec<(DBSessionId, String)>,
        redis: &RedisPool,
    ) -> Result<()> {
        Self::clear_cache(
            sessions
                .into_iter()
                .map(|(id, session)| (Some(id), Some(session), None))
                .chain(std::iter::once((None, None, Some(user_id))))
                .collect(),
            redis,
        )
        .await
    }
}
