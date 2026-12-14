use crate::database::Executor;
use anyhow::{Context, Result};
use sqlx::AssertSqlSafe;

use crate::database::{
    PgPool,
    models::{DBProjectId, DBUserId, project_item::DBProject},
};
use crate::models::ids::ProjectId;
use crate::test::database::TemporaryDatabase;

/// Static personal access token for use in [`AppendPat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pat(pub &'static str);

/// Dummy [`Pat`]s.
#[allow(missing_docs, reason = "self-explanatory")]
pub mod pat {
    use super::Pat;

    pub const ADMIN: Pat = Pat("mrp_patadmin");
    pub const MODERATOR: Pat = Pat("mrp_patmoderator");
    pub const USER: Pat = Pat("mrp_patuser");
    pub const FRIEND: Pat = Pat("mrp_patfriend");
    pub const ENEMY: Pat = Pat("mrp_patenemy");
}

/// Dummy session tokens, which act as a logged in user.
#[allow(missing_docs, reason = "self-explanatory")]
pub mod session {
    pub const ADMIN: &str = "mra_sessionadmin";
    pub const MODERATOR: &str = "mra_sessionmoderator";
    pub const USER: &str = "mra_sessionuser";
    pub const FRIEND: &str = "mra_sessionfriend";
    pub const ENEMY: &str = "mra_sessionenemy";
}

/// See [`AppendPat::append_pat`].
pub trait AppendPat {
    /// Appends a [`Pat`] authorization token to an
    /// [`actix_web::test::TestRequest`].
    #[must_use]
    fn append_pat(self, pat: Pat) -> Self;
}

impl AppendPat for actix_web::test::TestRequest {
    fn append_pat(self, pat: Pat) -> Self {
        self.append_header(("Authorization", pat.0))
    }
}

/// Mark a user's email as verified without using the email verification flow.
///
/// # Errors
///
/// Errors if the user does not exist or could not be updated.
pub async fn mark_email_verified(db: &PgPool, user_id: DBUserId) -> Result<()> {
    let result = sqlx::query!(
        "UPDATE users SET email_verified = TRUE WHERE id = $1",
        user_id.0,
    )
    .execute(db)
    .await
    .context("failed to mark user email as verified")?;

    anyhow::ensure!(result.rows_affected() == 1, "user does not exist");

    Ok(())
}

/// Returns a project to a never-reviewed draft that is not in review.
///
/// No API route can assign [`ReviewOutcome::NeverReviewed`], so tests
/// which need a draft project set it directly.
///
/// [`ReviewOutcome::NeverReviewed`]: crate::models::projects::ReviewOutcome::NeverReviewed
///
/// # Errors
///
/// Errors if the project does not exist or could not be updated.
pub async fn reset_project_to_draft(
    db: &TemporaryDatabase,
    project_id: ProjectId,
) -> Result<()> {
    let project_id = DBProjectId::from(project_id);
    let slug = sqlx::query_scalar!(
        r#"
        UPDATE mods
        SET review_outcome = 'never_reviewed', in_review = FALSE
        WHERE id = $1
        RETURNING slug
        "#,
        project_id as DBProjectId,
    )
    .fetch_one(&*db.pool)
    .await
    .context("failed to reset project to draft")?;

    DBProject::clear_cache(project_id, slug, None, &db.redis_pool)
        .await
        .context("failed to clear project cache")?;

    Ok(())
}

/// Dummy [`DBUserId`]s.
///
/// [`DBUserId`]: crate::database::models::DBUserId
pub mod user_id {
    use crate::database::models::DBUserId;

    pub const ADMIN: DBUserId = DBUserId(1);
    pub const MODERATOR: DBUserId = DBUserId(2);
    pub const USER: DBUserId = DBUserId(3);
    pub const FRIEND: DBUserId = DBUserId(4);
    pub const ENEMY: DBUserId = DBUserId(5);
}

/// Initialize the Minecraft metadata catalog in an isolated test database.
///
/// # Errors
///
/// Errors if the fixture could not be applied.
pub async fn add_minecraft_meta_dummy_data(db: &PgPool) -> Result<()> {
    db.execute(include_str!("../../fixtures/minecraft-meta-dummy-data.sql"))
        .await
        .context("failed to add Minecraft metadata dummy data")?;

    Ok(())
}

/// Initialize a database with dummy fixture data.
///
/// # Errors
///
/// Errors if the fixture could not be applied.
pub async fn add_dummy_data(db: &PgPool) -> Result<()> {
    // Fixture SQL only substitutes numeric values and hard-coded, quote-free tokens.
    db.execute(AssertSqlSafe(
        include_str!("../../fixtures/dummy_data.sql")
            //
            .replace("{{user_id::ADMIN}}", &user_id::ADMIN.0.to_string())
            .replace(
                "{{user_id::MODERATOR}}",
                &user_id::MODERATOR.0.to_string(),
            )
            .replace("{{user_id::USER}}", &user_id::USER.0.to_string())
            .replace("{{user_id::FRIEND}}", &user_id::FRIEND.0.to_string())
            .replace("{{user_id::ENEMY}}", &user_id::ENEMY.0.to_string())
            //
            .replace("{{pat::ADMIN}}", pat::ADMIN.0)
            .replace("{{pat::MODERATOR}}", pat::MODERATOR.0)
            .replace("{{pat::USER}}", pat::USER.0)
            .replace("{{pat::FRIEND}}", pat::FRIEND.0)
            .replace("{{pat::ENEMY}}", pat::ENEMY.0)
            //
            .replace("{{session::ADMIN}}", session::ADMIN)
            .replace("{{session::MODERATOR}}", session::MODERATOR)
            .replace("{{session::USER}}", session::USER)
            .replace("{{session::FRIEND}}", session::FRIEND)
            .replace("{{session::ENEMY}}", session::ENEMY)
            //
            .replace(
                "{{all_scopes}}",
                &crate::models::pats::Scopes::all().bits().to_string(),
            ),
    ))
    .await
    .context("failed to add dummy data")?;

    for user_id in [
        user_id::ADMIN,
        user_id::MODERATOR,
        user_id::USER,
        user_id::FRIEND,
        user_id::ENEMY,
    ] {
        mark_email_verified(db, user_id).await?;
    }

    Ok(())
}
