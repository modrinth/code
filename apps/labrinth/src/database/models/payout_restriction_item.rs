use anyhow::{Context, Result};

use crate::database::models::DBUserId;
use crate::models::payouts::{PayoutRestriction, PayoutRestrictionReason};

#[derive(Debug, Clone)]
pub struct DBPayoutRestriction {
    pub user_id: DBUserId,
    pub restriction: PayoutRestriction,
    pub why: Option<PayoutRestrictionReason>,
}

impl DBPayoutRestriction {
    pub async fn get<'a, E>(
        user_id: DBUserId,
        exec: E,
    ) -> Result<Option<PayoutRestriction>>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let row = sqlx::query!(
            "SELECT restriction FROM payout_restrictions WHERE user_id = $1",
            user_id as DBUserId,
        )
        .fetch_optional(exec)
        .await
        .context("fetching payout restriction")?;

        row.map(|row| {
            PayoutRestriction::from_string(&row.restriction).with_context(
                || format!("unknown payout restriction `{}`", row.restriction),
            )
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

    /// Soft-restricts payouts for a user. If the user already has any payout
    /// restriction, or is exempt, the write does nothing. Returns `true` if the soft
    /// restriction was applied.
    pub async fn soft_restrict<'a, E>(
        user_id: DBUserId,
        why: PayoutRestrictionReason,
        exec: E,
    ) -> Result<bool>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        let result = sqlx::query!(
            r#"
            INSERT INTO payout_restrictions (user_id, restriction, why)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id) DO NOTHING
            "#,
            user_id as DBUserId,
            PayoutRestriction::Soft.as_str(),
            sqlx::types::Json(&why)
                as sqlx::types::Json<&PayoutRestrictionReason>,
        )
        .execute(exec)
        .await
        .context("soft-restricting payouts")?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn upsert<'a, E>(
        user_id: DBUserId,
        restriction: PayoutRestriction,
        why: PayoutRestrictionReason,
        exec: E,
    ) -> Result<()>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        sqlx::query!(
            r#"
            INSERT INTO payout_restrictions (user_id, restriction, why)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id) DO UPDATE
            SET restriction = EXCLUDED.restriction,
                why = EXCLUDED.why,
                updated_at = now()
            "#,
            user_id as DBUserId,
            restriction.as_str(),
            sqlx::types::Json(&why)
                as sqlx::types::Json<&PayoutRestrictionReason>,
        )
        .execute(exec)
        .await
        .context("upserting payout restriction")?;

        Ok(())
    }
}
