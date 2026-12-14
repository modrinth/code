use anyhow::{Context, Result};

use crate::database::models::DBUserId;
use crate::models::payouts::PayoutRestriction;

#[derive(Debug, Clone)]
pub struct DBPayoutRestriction {
    pub user_id: DBUserId,
    pub restriction: PayoutRestriction,
    /// Internal note on why the restriction was applied.
    pub note: Option<String>,
}

impl DBPayoutRestriction {
    pub async fn get<'a, E>(
        user_id: DBUserId,
        exec: E,
    ) -> Result<Option<DBPayoutRestriction>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let row = sqlx::query!(
            "SELECT restriction, note FROM payout_restrictions WHERE user_id = $1",
            user_id as DBUserId,
        )
        .fetch_optional(exec)
        .await
        .context("fetching payout restriction")?;

        row.map(|row| {
            let restriction = PayoutRestriction::from_string(&row.restriction)
                .with_context(|| {
                    format!("unknown payout restriction `{}`", row.restriction)
                })?;

            anyhow::Ok(DBPayoutRestriction {
                user_id,
                restriction,
                note: row.note,
            })
        })
        .transpose()
    }

    /// Returns `false` if the user had no payout restriction.
    pub async fn delete<'a, E>(user_id: DBUserId, exec: E) -> Result<bool>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let result = sqlx::query!(
            "DELETE FROM payout_restrictions WHERE user_id = $1",
            user_id as DBUserId,
        )
        .execute(exec)
        .await
        .context("deleting payout restriction")?;

        Ok(result.rows_affected() > 0)
    }

    /// Soft-restricts payouts for a user, leaving any existing restriction
    /// (and its note) untouched. Returns `true` if the soft restriction was
    /// applied.
    pub async fn soft_restrict<'a, E>(
        user_id: DBUserId,
        note: &str,
        exec: E,
    ) -> Result<bool>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let result = sqlx::query!(
            r#"
            INSERT INTO payout_restrictions (user_id, restriction, note)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id) DO NOTHING
            "#,
            user_id as DBUserId,
            PayoutRestriction::Soft.as_str(),
            note,
        )
        .execute(exec)
        .await
        .context("soft-restricting payouts")?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn upsert<'a, E>(
        user_id: DBUserId,
        restriction: PayoutRestriction,
        note: Option<&str>,
        exec: E,
    ) -> Result<()>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        sqlx::query!(
            r#"
            INSERT INTO payout_restrictions (user_id, restriction, note)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id) DO UPDATE
            SET restriction = EXCLUDED.restriction, note = EXCLUDED.note
            "#,
            user_id as DBUserId,
            restriction.as_str(),
            note,
        )
        .execute(exec)
        .await
        .context("upserting payout restriction")?;

        Ok(())
    }
}
