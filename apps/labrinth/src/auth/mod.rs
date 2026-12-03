pub mod checks;
pub mod oauth;
pub mod templates;
pub mod validate;
pub use checks::{
    filter_enlisted_projects_ids, filter_enlisted_version_ids,
    filter_review_visible_project_ids, filter_visible_collections,
    filter_visible_project_ids, filter_visible_projects,
    is_review_visible_project, require_verified_email,
};
use serde::{Deserialize, Serialize};
pub use validate::{
    UserWithScopes, get_user_from_bearer_token, get_user_from_headers,
};

use crate::file_hosting::FileHostingError;
use crate::models::error::ApiError;
use actix_web::HttpResponse;
use actix_web::http::StatusCode;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AuthenticationError {
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
    #[error("An unknown database error occurred: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("Error while parsing JSON: {0}")]
    SerDe(#[from] serde_json::Error),
    #[error("Error while communicating to external provider")]
    Reqwest(#[from] reqwest::Error),
    #[error("Error uploading user profile picture")]
    FileHosting(#[from] FileHostingError),
    #[error("Error while decoding PAT: {0}")]
    Decoding(#[from] ariadne::ids::DecodingError),
    #[error("{0}")]
    Mail(#[from] crate::queue::email::MailError),
    #[error("Invalid Authentication Credentials")]
    InvalidCredentials,
    #[error("you must reauthenticate to perform this action")]
    PrivilegedTokenExpired,
    #[error("Authentication method was not valid")]
    InvalidAuthMethod,
    #[error("GitHub Token from incorrect Client ID")]
    InvalidClientId,
    #[error(
        "User email is already registered on Modrinth. Try 'Forgot password' to access your account."
    )]
    DuplicateEmail,
    #[error("Username is already taken on Modrinth.")]
    UsernameTaken,
    #[error(
        "This authentication provider is already linked to another Modrinth account."
    )]
    ProviderAlreadyLinked,
    #[error("Invalid state sent, you probably need to get a new websocket")]
    SocketError,
    #[error("Invalid callback URL specified")]
    Url,
    #[error("Your account is locked and cannot perform this action")]
    AccountLocked,
    #[error(
        "This permission has been removed from your account by a moderator"
    )]
    PermissionRemoved,
}

impl actix_web::ResponseError for AuthenticationError {
    fn status_code(&self) -> StatusCode {
        match self {
            AuthenticationError::Internal(..) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            AuthenticationError::Sqlx(..) => StatusCode::INTERNAL_SERVER_ERROR,
            AuthenticationError::SerDe(..) => StatusCode::BAD_REQUEST,
            AuthenticationError::Reqwest(..) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            AuthenticationError::InvalidCredentials
            | AuthenticationError::PrivilegedTokenExpired => {
                StatusCode::UNAUTHORIZED
            }
            AuthenticationError::Decoding(..) => StatusCode::BAD_REQUEST,
            AuthenticationError::Mail(..) => StatusCode::INTERNAL_SERVER_ERROR,
            AuthenticationError::InvalidAuthMethod => StatusCode::UNAUTHORIZED,
            AuthenticationError::InvalidClientId => StatusCode::UNAUTHORIZED,
            AuthenticationError::Url => StatusCode::BAD_REQUEST,
            AuthenticationError::FileHosting(..) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            AuthenticationError::DuplicateEmail => StatusCode::BAD_REQUEST,
            AuthenticationError::UsernameTaken => StatusCode::BAD_REQUEST,
            AuthenticationError::ProviderAlreadyLinked => {
                StatusCode::BAD_REQUEST
            }
            AuthenticationError::SocketError => StatusCode::BAD_REQUEST,
            AuthenticationError::AccountLocked => StatusCode::FORBIDDEN,
            AuthenticationError::PermissionRemoved => StatusCode::FORBIDDEN,
        }
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(ApiError {
            error: self.error_name(),
            description: self.to_string(),
            details: None,
        })
    }
}

impl AuthenticationError {
    pub fn error_name(&self) -> &'static str {
        match self {
            AuthenticationError::Internal(..) => "internal_error",
            AuthenticationError::Sqlx(..) => "database_error",
            AuthenticationError::SerDe(..) => "invalid_input",
            AuthenticationError::Reqwest(..) => "network_error",
            AuthenticationError::InvalidCredentials => "invalid_credentials",
            AuthenticationError::PrivilegedTokenExpired => {
                "privileged_token_expired"
            }
            AuthenticationError::Decoding(..) => "decoding_error",
            AuthenticationError::Mail(..) => "mail_error",
            AuthenticationError::InvalidAuthMethod => "invalid_auth_method",
            AuthenticationError::InvalidClientId => "invalid_client_id",
            AuthenticationError::Url => "url_error",
            AuthenticationError::FileHosting(..) => "file_hosting",
            AuthenticationError::DuplicateEmail => "duplicate_email",
            AuthenticationError::UsernameTaken => "username_taken",
            AuthenticationError::ProviderAlreadyLinked => {
                "provider_already_linked"
            }
            AuthenticationError::SocketError => "socket",
            AuthenticationError::AccountLocked => "account_locked",
            AuthenticationError::PermissionRemoved => "permission_removed",
        }
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Serialize,
    Deserialize,
    utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum AuthProvider {
    #[default]
    GitHub,
    Discord,
    Microsoft,
    GitLab,
    Google,
    Steam,
    PayPal,
}
