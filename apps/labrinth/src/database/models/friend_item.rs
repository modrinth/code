use crate::database::{PgTransaction, models::DBUserId};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

pub struct DBFriend {
    pub user_id: DBUserId,
    pub friend_id: DBUserId,
    pub created: DateTime<Utc>,
    pub accepted: bool,
}

impl DBFriend {
    pub async fn insert(
        &self,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query!(
            "
            INSERT INTO friends (user_id, friend_id, created, accepted)
            VALUES ($1, $2, $3, $4)
            ",
            self.user_id.0,
            self.friend_id.0,
            self.created,
            self.accepted,
        )
        .execute(&mut *transaction)
        .await?;

        Ok(())
    }

    pub async fn get_friend<'a, E>(
        user_id: DBUserId,
        friend_id: DBUserId,
        exec: E,
    ) -> Result<Option<DBFriend>, sqlx::Error>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let friend = sqlx::query!(
            "
            SELECT f.user_id, f.friend_id, f.created, f.accepted
            FROM friends f
            WHERE (f.user_id = $1 AND f.friend_id = $2) OR (f.user_id = $2 AND f.friend_id = $1)
            ",
            user_id.0,
            friend_id.0,
        )
        .fetch_optional(exec)
        .await?
            .map(|row| DBFriend {
                user_id: DBUserId(row.user_id),
                friend_id: DBUserId(row.friend_id),
                created: row.created,
                accepted: row.accepted,
            });

        Ok(friend)
    }

    pub async fn update_friend(
        user_id: DBUserId,
        friend_id: DBUserId,
        accepted: bool,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query!(
            "
            UPDATE friends
            SET accepted = $3
            WHERE (user_id = $1 AND friend_id = $2) OR (user_id = $2 AND friend_id = $1)
            ",
            user_id.0,
            friend_id.0,
            accepted,
        )
            .execute(&mut *transaction)
        .await?;

        Ok(())
    }

    pub async fn get_user_friends<'a, E>(
        user_id: DBUserId,
        accepted: Option<bool>,
        exec: E,
    ) -> Result<Vec<DBFriend>, sqlx::Error>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let friends = sqlx::query!(
            "
            SELECT f.user_id, f.friend_id, f.created, f.accepted
            FROM friends f
            WHERE f.user_id = $1 OR f.friend_id = $1
            ",
            user_id.0,
        )
        .fetch_all(exec)
        .await?
        .into_iter()
        .map(|row| DBFriend {
            user_id: DBUserId(row.user_id),
            friend_id: DBUserId(row.friend_id),
            created: row.created,
            accepted: row.accepted,
        })
        .filter(|x| accepted.is_none_or(|y| y == x.accepted))
        .collect::<Vec<_>>();

        Ok(friends)
    }

    pub async fn get_user_friends_last_seen<'a, E>(
        user_id: DBUserId,
        exec: E,
    ) -> Result<HashMap<DBUserId, DateTime<Utc>>, sqlx::Error>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let last_seen = sqlx::query!(
            r#"
            SELECT u.id, u.last_seen AS "last_seen!"
            FROM friends f
            INNER JOIN users u
                ON u.id = CASE WHEN f.user_id = $1 THEN f.friend_id ELSE f.user_id END
            LEFT JOIN user_preferences up ON up.user_id = u.id
            WHERE (f.user_id = $1 OR f.friend_id = $1)
                AND f.accepted
                AND u.last_seen IS NOT NULL
                AND (up.preferences -> 'social' ->> 'activity_privacy') IS DISTINCT FROM 'none'
            "#,
            user_id.0,
        )
        .fetch_all(exec)
        .await?
        .into_iter()
        .map(|row| (DBUserId(row.id), row.last_seen))
        .collect();

        Ok(last_seen)
    }

    pub async fn remove(
        user_id: DBUserId,
        friend_id: DBUserId,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query!(
            "
            DELETE FROM friends
            WHERE (user_id = $1 AND friend_id = $2) OR (user_id = $2 AND friend_id = $1)
            ",
            user_id.0 as i64,
            friend_id.0 as i64,
        )
            .execute(&mut *transaction)
        .await?;

        Ok(())
    }
}
