use crate::auth::validate::{
    extract_authorization_header, get_full_user_from_headers,
    get_user_record_from_bearer_token, require_privileged_bearer_token,
    require_privileged_token,
};
use crate::auth::{AuthProvider, AuthenticationError, get_user_from_headers};
use crate::database::PgPool;
use crate::database::PgTransaction;
use crate::database::models::flow_item::DBFlow;
use crate::database::models::notification_item::NotificationBuilder;
use crate::database::models::session_item::DBSession;
use crate::database::models::user_lock_item::DBUserLock;
use crate::database::models::{DBPasskey, DBPasskeyId, DBUser, DBUserId};
use crate::env::ENV;
use crate::file_hosting::{FileHost, FileHostPublicity};
use crate::models::error::ApiError as ApiErrorResponse;
use crate::models::ids::PasskeyId;
use crate::models::notifications::NotificationBody;
use crate::models::pats::Scopes;
use crate::models::users::{Badges, Role};
use crate::queue::email::EmailQueue;
use crate::queue::session::AuthQueue;
use crate::routes::ApiError;
use crate::routes::internal::session::{AuthSession, issue_auth_sessions};
use crate::util::captcha::check_turnstile;
use crate::util::error::ApiContext as _;
use crate::util::error::Context;
use crate::util::ext::get_image_ext;
use crate::util::http::HTTP_CLIENT;
use crate::util::img::upload_image_optimized;
use crate::util::neverbounce::{check_email, email_check_error_generic};
use crate::util::stripe::StripeContext as _;
use crate::util::usercheck::{
    DecisionAction, check_email_gate, gate_block_error,
};
use crate::util::validate::validation_errors_to_string;
use actix_http::header::LOCATION;
use actix_web::http::StatusCode;
use actix_web::web::{Data, Query};
use actix_web::{HttpRequest, HttpResponse, delete, get, patch, post, web};
use anyhow::anyhow;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use ariadne::ids::base62_impl::{parse_base62, to_base62};
use ariadne::ids::random_base62_rng;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use lettre::message::Mailbox;
use rand::RngExt;
use rand::distr::Alphanumeric;
use rand_chacha::ChaCha20Rng;
use rand_chacha::rand_core::SeedableRng;
use reqwest::header::AUTHORIZATION;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::str::FromStr;
use thiserror::Error;
use tracing::{debug, info, warn};
use url::Url;
use uuid::Uuid;
use validator::Validate;
use webauthn_rs::prelude::{
    CreationChallengeResponse, CredentialID, DiscoverableKey,
    PublicKeyCredential, RegisterPublicKeyCredential, RequestChallengeResponse,
    Webauthn, WebauthnError,
};
use xredis::RedisPool;
use zxcvbn::Score;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(
        web::scope("/auth")
            .service(init)
            .service(auth_callback)
            .service(exchange_login_code)
            .service(delete_auth_provider)
            .service(create_oauth_account)
            .service(validate_create_account_with_password)
            .service(create_account_with_password)
            .service(login_password)
            .service(login_2fa)
            .service(begin_2fa_flow)
            .service(finish_2fa_flow)
            .service(remove_2fa)
            .service(reset_password_begin)
            .service(change_password)
            .service(resend_verify_email)
            .service(set_email)
            .service(verify_email)
            .service(subscribe_newsletter)
            .service(get_newsletter_subscription_status)
            .service(discord_community_link)
            .service(register_passkey_start)
            .service(register_passkey_finish)
            .service(authenticate_passkey_start)
            .service(authenticate_passkey_finish)
            .service(list_passkeys)
            .service(rename_passkey)
            .service(delete_passkey),
    );
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TempUser {
    pub id: String,
    pub username: String,
    pub email: Option<String>,

    pub avatar_url: Option<String>,
    pub bio: Option<String>,

    pub country: Option<String>,
}

#[derive(Debug, Error)]
pub enum CreateAccountError {
    #[error(
        "User email is already registered on Modrinth. Try 'Forgot password' to access your account."
    )]
    DuplicateEmail,
    #[error("Username is already taken on Modrinth.")]
    UsernameTaken,
    #[error("{}", match .0 {
        Some(feedback) => format!("Password too weak: {feedback}"),
        None => "Specified password is too weak! Please improve its strength.".to_string(),
    })]
    WeakPassword(Option<String>),
    #[error("{0}")]
    InvalidInput(String),
    #[error(transparent)]
    Api(#[from] ApiError),
}

impl CreateAccountError {
    fn as_api_error(&self) -> ApiErrorResponse<'_> {
        match self {
            Self::UsernameTaken => ApiErrorResponse {
                error: "username_taken",
                description: self.to_string(),
                details: None,
            },
            Self::DuplicateEmail => ApiErrorResponse {
                error: "duplicate_email",
                description: self.to_string(),
                details: None,
            },
            Self::WeakPassword(_) => ApiErrorResponse {
                error: "weak_password",
                description: self.to_string(),
                details: None,
            },
            Self::InvalidInput(_) => ApiErrorResponse {
                error: "invalid_input",
                description: self.to_string(),
                details: None,
            },
            Self::Api(error) => error.as_api_error(),
        }
    }
}

impl actix_web::ResponseError for CreateAccountError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::UsernameTaken
            | Self::DuplicateEmail
            | Self::WeakPassword(_)
            | Self::InvalidInput(_) => StatusCode::BAD_REQUEST,
            Self::Api(error) => actix_web::ResponseError::status_code(error),
        }
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(self.as_api_error())
    }
}

impl TempUser {
    async fn create_account(
        self,
        provider: AuthProvider,
        transaction: &mut PgTransaction<'_>,
        client: &PgPool,
        file_host: &dyn FileHost,
        redis: &RedisPool,
        username: String,
        sign_up_newsletter: bool,
    ) -> Result<DBUserId, CreateAccountError> {
        if let Some(email) = &self.email
            && crate::database::models::DBUser::get_by_email(email, client)
                .await
                .internal_context("fetching existing user by email")?
                .is_some()
        {
            return Err(CreateAccountError::DuplicateEmail);
        }

        let user_id = crate::database::models::generate_user_id(transaction)
            .await
            .internal_context("generating user ID")?;

        let existing_id = DBUser::get(&username, client, redis)
            .await
            .internal_context("fetching existing user by ID")?;

        if existing_id.is_some() {
            return Err(CreateAccountError::UsernameTaken);
        }

        let (avatar_url, raw_avatar_url) = if let Some(avatar_url) =
            self.avatar_url
        {
            let res = HTTP_CLIENT
                .get(&avatar_url)
                .send()
                .await
                .internal_context("fetching OAuth user avatar")?;
            let headers = res.headers().clone();

            let img_data = if let Some(content_type) = headers
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|ct| ct.to_str().ok())
            {
                get_image_ext(content_type)
            } else {
                avatar_url.rsplit('.').next()
            };

            if let Some(ext) = img_data {
                let bytes = res
                    .bytes()
                    .await
                    .internal_context("reading OAuth user avatar")?;

                let upload_result = upload_image_optimized(
                    &format!("user/{}", ariadne::ids::UserId::from(user_id)),
                    FileHostPublicity::Public,
                    bytes,
                    ext,
                    Some(96),
                    Some(1.0),
                    file_host,
                )
                .await;

                if let Ok(upload_result) = upload_result {
                    (Some(upload_result.url), Some(upload_result.raw_url))
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        DBUser {
            id: user_id,
            github_id: if provider == AuthProvider::GitHub {
                Some(
                    self.id
                        .clone()
                        .parse()
                        .internal_context("parsing GitHub user ID")?,
                )
            } else {
                None
            },
            discord_id: if provider == AuthProvider::Discord {
                Some(
                    self.id
                        .parse()
                        .internal_context("parsing Discord user ID")?,
                )
            } else {
                None
            },
            gitlab_id: if provider == AuthProvider::GitLab {
                Some(
                    self.id
                        .parse()
                        .internal_context("parsing GitLab user ID")?,
                )
            } else {
                None
            },
            google_id: if provider == AuthProvider::Google {
                Some(self.id.clone())
            } else {
                None
            },
            steam_id: if provider == AuthProvider::Steam {
                Some(
                    self.id
                        .parse()
                        .internal_context("parsing Steam user ID")?,
                )
            } else {
                None
            },
            microsoft_id: if provider == AuthProvider::Microsoft {
                Some(self.id.clone())
            } else {
                None
            },
            password: None,
            paypal_id: if provider == AuthProvider::PayPal {
                Some(self.id)
            } else {
                None
            },
            paypal_country: self.country,
            paypal_email: if provider == AuthProvider::PayPal {
                self.email.clone()
            } else {
                None
            },
            venmo_handle: None,
            stripe_customer_id: None,
            totp_secret: None,
            username,
            email: self.email.clone(),
            email_verified: false,
            avatar_url,
            raw_avatar_url,
            bio: self.bio,
            created: Utc::now(),
            role: Role::Developer.to_string(),
            badges: Badges::default(),
            campaign_pride_26: None,
            allow_friend_requests: true,
            is_subscribed_to_newsletter: sign_up_newsletter,
            eligibility_verified_at: Some(Utc::now()),
            lock: None,
            restriction: None,
        }
        .insert(transaction)
        .await
        .internal_context("inserting user into database")?;

        Ok(user_id)
    }
}

impl AuthProvider {
    pub fn get_redirect_url(
        &self,
        state: String,
    ) -> Result<String, AuthenticationError> {
        let self_addr = &ENV.SELF_ADDR;
        let raw_redirect_uri = format!("{self_addr}/v2/auth/callback");
        let redirect_uri = urlencoding::encode(&raw_redirect_uri);

        Ok(match self {
            AuthProvider::GitHub => {
                let client_id = &ENV.GITHUB_CLIENT_ID;

                format!(
                    "https://github.com/login/oauth/authorize?client_id={client_id}&prompt=select_account&state={state}&scope=read%3Auser%20user%3Aemail&redirect_uri={redirect_uri}",
                )
            }
            AuthProvider::Discord => {
                let client_id = &ENV.DISCORD_CLIENT_ID;

                format!(
                    "https://discord.com/api/oauth2/authorize?client_id={client_id}&state={state}&response_type=code&scope=identify%20email&redirect_uri={redirect_uri}"
                )
            }
            AuthProvider::Microsoft => {
                let client_id = &ENV.MICROSOFT_CLIENT_ID;

                format!(
                    "https://login.live.com/oauth20_authorize.srf?client_id={client_id}&response_type=code&scope=user.read&state={state}&prompt=select_account&redirect_uri={redirect_uri}"
                )
            }
            AuthProvider::GitLab => {
                let client_id = &ENV.GITLAB_CLIENT_ID;

                format!(
                    "https://gitlab.com/oauth/authorize?client_id={client_id}&state={state}&scope=read_user+profile+email&response_type=code&redirect_uri={redirect_uri}",
                )
            }
            AuthProvider::Google => {
                let client_id = &ENV.GOOGLE_CLIENT_ID;

                format!(
                    "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&prompt=select_account&state={}&scope={}&response_type=code&redirect_uri={}",
                    client_id,
                    state,
                    urlencoding::encode(
                        "https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile"
                    ),
                    redirect_uri,
                )
            }
            AuthProvider::Steam => {
                format!(
                    "https://steamcommunity.com/openid/login?openid.ns={}&openid.mode={}&openid.return_to={}{}{}&openid.realm={}&openid.identity={}&openid.claimed_id={}",
                    urlencoding::encode("http://specs.openid.net/auth/2.0"),
                    "checkid_setup",
                    redirect_uri,
                    urlencoding::encode("?state="),
                    state,
                    self_addr,
                    "http://specs.openid.net/auth/2.0/identifier_select",
                    "http://specs.openid.net/auth/2.0/identifier_select",
                )
            }
            AuthProvider::PayPal => {
                let api_url = &ENV.PAYPAL_API_URL;
                let client_id = &ENV.PAYPAL_CLIENT_ID;

                let auth_url = if api_url.contains("sandbox") {
                    "sandbox.paypal.com"
                } else {
                    "paypal.com"
                };

                format!(
                    "https://{auth_url}/connect?flowEntry=static&client_id={client_id}&scope={}&response_type=code&redirect_uri={redirect_uri}&state={state}",
                    urlencoding::encode(
                        "openid email address https://uri.paypal.com/services/paypalattributes"
                    ),
                )
            }
        })
    }

    pub async fn get_token(
        &self,
        query: HashMap<String, String>,
    ) -> Result<String, AuthenticationError> {
        let redirect_uri = format!("{}/v2/auth/callback", &ENV.SELF_ADDR);

        #[derive(Deserialize)]
        struct AccessToken {
            pub access_token: String,
        }

        let res = match self {
            AuthProvider::GitHub => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let client_id = ENV.GITHUB_CLIENT_ID.as_str();
                let client_secret = ENV.GITHUB_CLIENT_SECRET.as_str();

                let url = format!(
                    "https://github.com/login/oauth/access_token?client_id={client_id}&client_secret={client_secret}&code={code}&redirect_uri={redirect_uri}"
                );

                let token: AccessToken = HTTP_CLIENT
                    .post(&url)
                    .header(reqwest::header::ACCEPT, "application/json")
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
            AuthProvider::Discord => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let client_id = ENV.DISCORD_CLIENT_ID.as_str();
                let client_secret = ENV.DISCORD_CLIENT_SECRET.as_str();

                let mut map = HashMap::new();
                map.insert("client_id", client_id);
                map.insert("client_secret", client_secret);
                map.insert("code", code);
                map.insert("grant_type", "authorization_code");
                map.insert("redirect_uri", &redirect_uri);

                let token: AccessToken = HTTP_CLIENT
                    .post("https://discord.com/api/v10/oauth2/token")
                    .header(reqwest::header::ACCEPT, "application/json")
                    .form(&map)
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
            AuthProvider::Microsoft => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let client_id = ENV.MICROSOFT_CLIENT_ID.as_str();
                let client_secret = ENV.MICROSOFT_CLIENT_SECRET.as_str();

                let mut map = HashMap::new();
                map.insert("client_id", client_id);
                map.insert("client_secret", client_secret);
                map.insert("code", code);
                map.insert("grant_type", "authorization_code");
                map.insert("redirect_uri", &redirect_uri);

                let token: AccessToken = HTTP_CLIENT
                    .post("https://login.live.com/oauth20_token.srf")
                    .header(reqwest::header::ACCEPT, "application/json")
                    .form(&map)
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
            AuthProvider::GitLab => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let client_id = ENV.GITLAB_CLIENT_ID.as_str();
                let client_secret = ENV.GITLAB_CLIENT_SECRET.as_str();

                let mut map = HashMap::new();
                map.insert("client_id", client_id);
                map.insert("client_secret", client_secret);
                map.insert("code", code);
                map.insert("grant_type", "authorization_code");
                map.insert("redirect_uri", &redirect_uri);

                let token: AccessToken = HTTP_CLIENT
                    .post("https://gitlab.com/oauth/token")
                    .header(reqwest::header::ACCEPT, "application/json")
                    .form(&map)
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
            AuthProvider::Google => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let client_id = ENV.GOOGLE_CLIENT_ID.as_str();
                let client_secret = ENV.GOOGLE_CLIENT_SECRET.as_str();

                let mut map = HashMap::new();
                map.insert("client_id", client_id);
                map.insert("client_secret", client_secret);
                map.insert("code", code);
                map.insert("grant_type", "authorization_code");
                map.insert("redirect_uri", &redirect_uri);

                let token: AccessToken = HTTP_CLIENT
                    .post("https://oauth2.googleapis.com/token")
                    .header(reqwest::header::ACCEPT, "application/json")
                    .form(&map)
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
            AuthProvider::Steam => {
                let mut form = HashMap::new();

                let signed = query
                    .get("openid.signed")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                form.insert(
                    "openid.assoc_handle".to_string(),
                    &**query.get("openid.assoc_handle").ok_or_else(|| {
                        AuthenticationError::InvalidCredentials
                    })?,
                );
                form.insert("openid.signed".to_string(), &**signed);
                form.insert(
                    "openid.sig".to_string(),
                    &**query.get("openid.sig").ok_or_else(|| {
                        AuthenticationError::InvalidCredentials
                    })?,
                );
                form.insert(
                    "openid.ns".to_string(),
                    "http://specs.openid.net/auth/2.0",
                );
                form.insert("openid.mode".to_string(), "check_authentication");

                for val in signed.split(',') {
                    if let Some(arr_val) = query.get(&format!("openid.{val}")) {
                        form.insert(format!("openid.{val}"), &**arr_val);
                    }
                }

                let res = HTTP_CLIENT
                    .post("https://steamcommunity.com/openid/login")
                    .header("Accept-language", "en")
                    .form(&form)
                    .send()
                    .await?
                    .text()
                    .await?;

                if res.contains("is_valid:true") {
                    let identity =
                        query.get("openid.identity").ok_or_else(|| {
                            AuthenticationError::InvalidCredentials
                        })?;

                    identity
                        .rsplit('/')
                        .next()
                        .ok_or_else(|| AuthenticationError::InvalidCredentials)?
                        .to_string()
                } else {
                    return Err(AuthenticationError::InvalidCredentials);
                }
            }
            AuthProvider::PayPal => {
                let code = query
                    .get("code")
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)?;
                let api_url = ENV.PAYPAL_API_URL.as_str();
                let client_id = ENV.PAYPAL_CLIENT_ID.as_str();
                let client_secret = ENV.PAYPAL_CLIENT_SECRET.as_str();

                let mut map = HashMap::new();
                map.insert("code", code.as_str());
                map.insert("grant_type", "authorization_code");

                let token: AccessToken = HTTP_CLIENT
                    .post(format!("{api_url}oauth2/token"))
                    .header(reqwest::header::ACCEPT, "application/json")
                    .header(
                        AUTHORIZATION,
                        format!(
                            "Basic {}",
                            base64::engine::general_purpose::STANDARD
                                .encode(format!("{client_id}:{client_secret}"))
                        ),
                    )
                    .form(&map)
                    .send()
                    .await?
                    .json()
                    .await?;

                token.access_token
            }
        };

        Ok(res)
    }

    pub async fn get_user(
        &self,
        token: &str,
    ) -> Result<TempUser, AuthenticationError> {
        let res = match self {
            AuthProvider::GitHub => {
                let response = HTTP_CLIENT
                    .get("https://api.github.com/user")
                    .header(AUTHORIZATION, format!("token {token}"))
                    .send()
                    .await?;

                if token.starts_with("gho_") {
                    let client_id = response
                        .headers()
                        .get("x-oauth-client-id")
                        .and_then(|x| x.to_str().ok());

                    if client_id != Some(ENV.GITHUB_CLIENT_ID.as_str()) {
                        return Err(AuthenticationError::InvalidClientId);
                    }
                }

                #[derive(Serialize, Deserialize, Debug)]
                pub struct GitHubUser {
                    pub login: String,
                    pub id: u64,
                    pub avatar_url: String,
                    pub name: Option<String>,
                    pub email: Option<String>,
                    pub bio: Option<String>,
                }

                let github_user: GitHubUser = response.json().await?;

                TempUser {
                    id: github_user.id.to_string(),
                    username: github_user.login,
                    email: github_user.email,
                    avatar_url: Some(github_user.avatar_url),
                    bio: github_user.bio,
                    country: None,
                }
            }
            AuthProvider::Discord => {
                #[derive(Serialize, Deserialize, Debug)]
                pub struct DiscordUser {
                    pub username: String,
                    pub id: String,
                    pub avatar: Option<String>,
                    pub global_name: Option<String>,
                    pub email: Option<String>,
                }

                let discord_user: DiscordUser = HTTP_CLIENT
                    .get("https://discord.com/api/v10/users/@me")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send()
                    .await?
                    .json()
                    .await?;

                let id = discord_user.id.clone();
                TempUser {
                    id: discord_user.id,
                    username: discord_user.username,
                    email: discord_user.email,
                    avatar_url: discord_user.avatar.map(|x| {
                        format!(
                            "https://cdn.discordapp.com/avatars/{id}/{x}.webp"
                        )
                    }),
                    bio: None,
                    country: None,
                }
            }
            AuthProvider::Microsoft => {
                #[derive(Deserialize, Debug)]
                #[serde(rename_all = "camelCase")]
                pub struct MicrosoftUser {
                    pub id: String,
                    pub mail: Option<String>,
                    pub user_principal_name: String,
                }

                let microsoft_user: MicrosoftUser = HTTP_CLIENT
                    .get("https://graph.microsoft.com/v1.0/me?$select=id,displayName,mail,userPrincipalName")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send()
                    .await?.json().await?;

                TempUser {
                    id: microsoft_user.id,
                    username: microsoft_user
                        .user_principal_name
                        .split('@')
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                    email: microsoft_user.mail,
                    avatar_url: None,
                    bio: None,
                    country: None,
                }
            }
            AuthProvider::GitLab => {
                #[derive(Serialize, Deserialize, Debug)]
                pub struct GitLabUser {
                    pub id: i32,
                    pub username: String,
                    pub email: Option<String>,
                    pub avatar_url: Option<String>,
                    pub name: Option<String>,
                    pub bio: Option<String>,
                }

                let gitlab_user: GitLabUser = HTTP_CLIENT
                    .get("https://gitlab.com/api/v4/user")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send()
                    .await?
                    .json()
                    .await?;

                TempUser {
                    id: gitlab_user.id.to_string(),
                    username: gitlab_user.username,
                    email: gitlab_user.email,
                    avatar_url: gitlab_user.avatar_url,
                    bio: gitlab_user.bio,
                    country: None,
                }
            }
            AuthProvider::Google => {
                #[derive(Deserialize, Debug)]
                pub struct GoogleUser {
                    pub id: String,
                    pub email: String,
                    pub picture: Option<String>,
                }

                let google_user: GoogleUser = HTTP_CLIENT
                    .get("https://www.googleapis.com/userinfo/v2/me")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send()
                    .await?
                    .json()
                    .await?;

                TempUser {
                    id: google_user.id,
                    username: google_user
                        .email
                        .split('@')
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                    email: Some(google_user.email),
                    avatar_url: google_user.picture,
                    bio: None,
                    country: None,
                }
            }
            AuthProvider::Steam => {
                let api_key = &ENV.STEAM_API_KEY;

                #[derive(Deserialize)]
                struct SteamResponse {
                    response: Players,
                }

                #[derive(Deserialize)]
                struct Players {
                    players: Vec<Player>,
                }

                #[derive(Deserialize)]
                struct Player {
                    steamid: String,
                    profileurl: String,
                    avatar: Option<String>,
                }

                let response: String = HTTP_CLIENT
                    .get(
                        format!(
                            "https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v0002/?key={api_key}&steamids={token}"
                        )
                    )
                    .send()
                    .await?
                    .text()
                    .await?;

                let mut response: SteamResponse =
                    serde_json::from_str(&response)?;

                if let Some(player) = response.response.players.pop() {
                    let username = player
                        .profileurl
                        .trim_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(&player.steamid)
                        .to_string();
                    TempUser {
                        id: player.steamid,
                        username,
                        email: None,
                        avatar_url: player.avatar,
                        bio: None,
                        country: None,
                    }
                } else {
                    return Err(AuthenticationError::InvalidCredentials);
                }
            }
            AuthProvider::PayPal => {
                #[derive(Deserialize, Debug)]
                pub struct PayPalUser {
                    pub payer_id: String,
                    pub email: String,
                    pub picture: Option<String>,
                    pub address: PayPalAddress,
                }

                #[derive(Deserialize, Debug)]
                pub struct PayPalAddress {
                    pub country: String,
                }

                let api_url = &ENV.PAYPAL_API_URL;

                let paypal_user: PayPalUser = HTTP_CLIENT
                    .get(format!(
                        "{api_url}identity/openidconnect/userinfo?schema=openid"
                    ))
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .send()
                    .await?
                    .json()
                    .await?;

                TempUser {
                    id: paypal_user.payer_id,
                    username: paypal_user
                        .email
                        .split('@')
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                    email: Some(paypal_user.email),
                    avatar_url: paypal_user.picture,
                    bio: None,
                    country: Some(paypal_user.address.country),
                }
            }
        };

        Ok(res)
    }

    pub async fn get_user_id<'a, 'b, E>(
        &self,
        id: &str,
        executor: E,
    ) -> Result<Option<crate::database::models::DBUserId>, AuthenticationError>
    where
        E: crate::database::Executor<'a, Database = sqlx::Postgres>,
    {
        Ok(match self {
            AuthProvider::GitHub => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE github_id = $1",
                    id.parse::<i64>()
                        .map_err(|_| AuthenticationError::InvalidCredentials)?
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::Discord => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE discord_id = $1",
                    id.parse::<i64>()
                        .map_err(|_| AuthenticationError::InvalidCredentials)?
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::Microsoft => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE microsoft_id = $1",
                    id
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::GitLab => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE gitlab_id = $1",
                    id.parse::<i64>()
                        .map_err(|_| AuthenticationError::InvalidCredentials)?
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::Google => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE google_id = $1",
                    id
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::Steam => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE steam_id = $1",
                    id.parse::<i64>()
                        .map_err(|_| AuthenticationError::InvalidCredentials)?
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
            AuthProvider::PayPal => {
                let value = sqlx::query!(
                    "SELECT id FROM users WHERE paypal_id = $1",
                    id
                )
                .fetch_optional(executor)
                .await?;

                value.map(|x| crate::database::models::DBUserId(x.id))
            }
        })
    }

    pub async fn update_user_id(
        &self,
        user_id: crate::database::models::DBUserId,
        id: Option<&str>,
        transaction: &mut PgTransaction<'_>,
    ) -> Result<(), AuthenticationError> {
        match self {
            AuthProvider::GitHub => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET github_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id.and_then(|x| x.parse::<i64>().ok())
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::Discord => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET discord_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id.and_then(|x| x.parse::<i64>().ok())
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::Microsoft => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET microsoft_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id,
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::GitLab => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET gitlab_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id.and_then(|x| x.parse::<i64>().ok())
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::Google => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET google_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id,
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::Steam => {
                sqlx::query!(
                    "
                    UPDATE users
                    SET steam_id = $2
                    WHERE (id = $1)
                    ",
                    user_id as crate::database::models::DBUserId,
                    id.and_then(|x| x.parse::<i64>().ok())
                )
                .execute(&mut *transaction)
                .await?;
            }
            AuthProvider::PayPal => {
                if id.is_none() {
                    sqlx::query!(
                        "
                        UPDATE users
                        SET paypal_country = NULL, paypal_email = NULL, paypal_id = NULL
                        WHERE (id = $1)
                        ",
                        user_id as crate::database::models::DBUserId,
                    )
                    .execute(&mut *transaction)
                    .await?;
                } else {
                    sqlx::query!(
                        "
                        UPDATE users
                        SET paypal_id = $2
                        WHERE (id = $1)
                        ",
                        user_id as crate::database::models::DBUserId,
                        id,
                    )
                    .execute(&mut *transaction)
                    .await?;
                }
            }
        }

        Ok(())
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AuthProvider::GitHub => "GitHub",
            AuthProvider::Discord => "Discord",
            AuthProvider::Microsoft => "Microsoft",
            AuthProvider::GitLab => "GitLab",
            AuthProvider::Google => "Google",
            AuthProvider::Steam => "Steam",
            AuthProvider::PayPal => "PayPal",
        }
    }
}

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
pub struct AuthorizationInit {
    pub url: Url,
    #[serde(default)]
    pub provider: AuthProvider,
    pub token: Option<String>,
    /// If the user is already logged in, and is linking a PayPal account,
    /// this will be set to the user's auth token from the frontend.
    /// Only first-party session tokens may authorize linking.
    pub auth_token: Option<String>,
    /// S256 PKCE challenge from the browser tab that started sign-in.
    /// Required when this flow will issue a session. Ignored for provider linking.
    #[serde(default)]
    pub code_challenge: Option<String>,
}
#[derive(Serialize, Deserialize, utoipa::ToSchema)]
pub struct Authorization {
    pub code: String,
    pub state: String,
}

// Init link takes us to GitHub API and calls back to callback endpoint with a code and state
// http://localhost:8000/auth/init?url=https://modrinth.com
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
	params(
		("url" = Url, Query),
		("provider" = Option<AuthProvider>, Query),
		("token" = Option<String>, Query),
        ("auth_token" = Option<String>, Query),
        ("code_challenge" = Option<String>, Query)
	),
	responses((status = TEMPORARY_REDIRECT), (status = OK))
)]
#[get("/init")]
pub async fn init(
    req: HttpRequest,
    Query(info): Query<AuthorizationInit>, // callback url
    client: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, AuthenticationError> {
    // If a user is logging into an OAuth method while already logged in,
    // this may be present.
    //
    // This can happen when linking to a PayPal account (logging in) when already
    // logged in.
    let existing_user_id = if let Some(auth_token) = &info.auth_token {
        if !auth_token.starts_with("mra_") {
            return Err(AuthenticationError::InvalidCredentials);
        }

        require_privileged_bearer_token(auth_token, &**client, &redis).await?;

        let (scopes, user) = get_user_record_from_bearer_token(
            &req,
            Some(auth_token),
            &**client,
            &redis,
            &session_queue,
            false,
        )
        .await?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

        if !scopes.contains(Scopes::USER_AUTH_WRITE) {
            return Err(AuthenticationError::InvalidCredentials);
        }

        Some(user.id)
    } else {
        None
    };

    debug!(
        ?existing_user_id,
        auth_token_present = %info.auth_token.is_some(),
        "Starting authentication flow"
    );

    let url = info.url;
    let domain = url.host_str().ok_or(AuthenticationError::Url)?;
    if !ENV
        .ALLOWED_CALLBACK_URLS
        .iter()
        .any(|x| domain.ends_with(x))
        && domain != "modrinth.com"
    {
        return Err(AuthenticationError::Url);
    }

    let user_id = if let Some(token) = &info.token {
        // Linking a new auth provider changes how the account can be accessed,
        // so only first-party session tokens may authorize this flow. OAuth and
        // PAT tokens can be delegated or stored outside an interactive login.
        if !token.starts_with("mra_") {
            return Err(AuthenticationError::InvalidCredentials);
        }

        require_privileged_bearer_token(token, &**client, &redis).await?;

        let (scopes, user) = get_user_record_from_bearer_token(
            &req,
            Some(token),
            &**client,
            &redis,
            &session_queue,
            false,
        )
        .await?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

        if !scopes.contains(Scopes::USER_AUTH_WRITE) {
            return Err(AuthenticationError::InvalidCredentials);
        }

        Some(user.id)
    } else {
        None
    };

    let session_id = if let Some(token) =
        if info.provider == AuthProvider::PayPal {
            info.auth_token.as_ref()
        } else {
            info.token.as_ref()
        } {
        let session = DBSession::get(token, &**client, &redis)
            .await?
            .ok_or(AuthenticationError::InvalidCredentials)?;
        Some(session.id)
    } else {
        None
    };

    if let Some(challenge) = &info.code_challenge
        && !is_s256_code_challenge(challenge)
    {
        return Err(AuthenticationError::InvalidCredentials);
    }

    let state = DBFlow::OAuth {
        user_id,
        url,
        provider: info.provider,
        existing_user_id,
        session_id,
    }
    .insert(Duration::minutes(30), &redis)
    .await?;

    if let Some(challenge) = &info.code_challenge {
        store_oauth_code_challenge(&redis, &state, challenge).await?;
    }

    let url = info.provider.get_redirect_url(state)?;
    Ok(HttpResponse::TemporaryRedirect()
        .append_header(("Location", &*url))
        .json(serde_json::json!({ "url": url })))
}

#[utoipa::path(
	context_path = "/auth",
	tag = "auth", responses((status = OK))
)]
#[get("/callback")]
pub async fn auth_callback(
    Query(query): Query<HashMap<String, String>>,
    client: Data<PgPool>,
    redis: Data<RedisPool>,
) -> Result<HttpResponse, crate::auth::templates::ErrorPage> {
    let state_string = query
        .get("state")
        .ok_or_else(|| AuthenticationError::InvalidCredentials)?
        .clone();

    let state = state_string.clone();
    let res: Result<HttpResponse, AuthenticationError> = async move {
        let flow = DBFlow::take(&state, &redis)
            .await
            .context("failed to take flow state")?
            .context("no flow for state")?;

        // Extract cookie header from request
        let DBFlow::OAuth {
            user_id,
            provider,
            url,
            existing_user_id,
            session_id,
        } = flow
        else {
            return Err(AuthenticationError::Internal(anyhow!(
                "invalid flow kind"
            )));
        };

        let linking_user_id = if provider == AuthProvider::PayPal {
            existing_user_id
        } else {
            user_id
        };
        if let Some(linking_user_id) = linking_user_id {
            let session_id =
                session_id.ok_or(AuthenticationError::InvalidCredentials)?;
            let session = DBSession::get_id(session_id, &**client, &redis)
                .await?
                .ok_or(AuthenticationError::InvalidCredentials)?;
            if session.user_id != linking_user_id {
                return Err(AuthenticationError::InvalidCredentials);
            }
            require_privileged_bearer_token(
                &session.session,
                &**client,
                &redis,
            )
            .await?;
        }

        let token = provider
            .get_token(query)
            .await
            .context("failed to get token from provider")?;
        let oauth_user = provider
            .get_user(&token)
            .await
            .context("failed to get user from provider")?;

        let mut transaction = client
            .begin()
            .await
            .context("failed to begin transaction")?;

        // PayPal isn't actually an SSO method; we allow users to link their PayPal
        // account to their Modrinth account via this OAuth flow. However, we MUST
        // NOT actually create an account with their username.
        //
        // Instead, we check who they're already logged in as, and just update
        // the PayPal info for that account.
        if provider == AuthProvider::PayPal {
            let existing_user_id = existing_user_id.context(
                "attempting to link a PayPal account without being logged in",
            )?;

            if DBUserLock::exists(existing_user_id, &mut transaction).await? {
                return Err(AuthenticationError::AccountLocked);
            }

            crate::database::advisory_lock::AdvisoryLock::PayPalAccount(
                oauth_user.id.clone(),
            )
            .acquire(&mut transaction)
            .await
            .context("failed to lock PayPal account for linking")?;

            let linked_user_id = provider
                .get_user_id(&oauth_user.id, &mut transaction)
                .await
                .context("failed to get linked user ID from PayPal")?;

            if linked_user_id.is_some_and(|id| id != existing_user_id) {
                return Err(AuthenticationError::ProviderAlreadyLinked);
            }

            sqlx::query!(
                "
                UPDATE users
                SET paypal_country = $1, paypal_email = $2, paypal_id = $3
                WHERE id = $4
                ",
                oauth_user.country,
                oauth_user.email,
                oauth_user.id,
                existing_user_id as DBUserId,
            )
            .execute(&mut transaction)
            .await
            .context("failed to update user PayPal info")?;

            transaction
                .commit()
                .await
                .context("failed to commit transaction")?;
            crate::database::models::DBUser::clear_caches(
                &[(existing_user_id, None)],
                &redis,
            )
            .await
            .context("failed to clear user caches")?;

            return Ok(HttpResponse::TemporaryRedirect()
                .append_header(("Location", url.as_str()))
                .json(serde_json::json!({ "url": url })));
        }

        let user_id_opt = provider
            .get_user_id(&oauth_user.id, &**client)
            .await
            .context("failed to get user ID from provider")?;

        if let Some(id) = user_id {
            if user_id_opt.is_some() {
                return Err(AuthenticationError::ProviderAlreadyLinked);
            }

            provider
                .update_user_id(id, Some(&oauth_user.id), &mut transaction)
                .await?;

            let user =
                crate::database::models::DBUser::get_id(id, &**client, &redis)
                    .await?;

            if let Some(user) = user {
                NotificationBuilder {
                    body: NotificationBody::AuthProviderAdded {
                        provider: provider.as_str().to_string(),
                    },
                }
                .insert(user.id, &mut transaction, &redis)
                .await?;
            }

            transaction.commit().await?;
            crate::database::models::DBUser::clear_caches(
                &[(id, None)],
                &redis,
            )
            .await?;

            Ok(HttpResponse::TemporaryRedirect()
                .append_header(("Location", url.as_str()))
                .json(serde_json::json!({ "url": url })))
        } else if let Some(user_id) = user_id_opt {
            let user = crate::database::models::DBUser::get_id(
                user_id, &**client, &redis,
            )
            .await?
            .ok_or_else(|| AuthenticationError::InvalidCredentials)?;

            if user.totp_secret.is_some() {
                let flow = DBFlow::Login2FA { user_id: user.id }
                    .insert(Duration::minutes(30), &redis)
                    .await?;

                let mut redirect_url = url.clone();
                redirect_url
                    .query_pairs_mut()
                    .append_pair("error", "2fa_required")
                    .append_pair("flow", &flow);

                Ok(HttpResponse::TemporaryRedirect()
                    .append_header((LOCATION, redirect_url.as_str()))
                    .json(serde_json::json!({ "url": redirect_url })))
            } else {
                transaction.rollback().await.context(
                    "rolling back authentication transaction before login code",
                )?;

                let code_challenge =
                    take_oauth_code_challenge(&redis, &state).await?;
                let Some(code_challenge) = code_challenge else {
                    let mut redirect_url = url.clone();
                    redirect_url
                        .query_pairs_mut()
                        .append_pair("error", "sign_in_code_required");

                    return Ok(HttpResponse::TemporaryRedirect()
                        .append_header((LOCATION, redirect_url.as_str()))
                        .json(serde_json::json!({ "url": redirect_url })));
                };

                let code = insert_pending_login_code(
                    &redis,
                    user_id,
                    &code_challenge,
                    requests_app_session(&url),
                )
                .await?;
                let mut redirect_url = url.clone();
                redirect_url.query_pairs_mut().append_pair("code", &code);

                Ok(HttpResponse::TemporaryRedirect()
                    .append_header((LOCATION, redirect_url.as_str()))
                    .json(serde_json::json!({ "url": redirect_url })))
            }
        } else {
            // user doesn't already exist; the user wants to create a new Modrinth account
            // linked to their OAuth account.
            // for this, we redirect them to a frontend page which lets them set a username.
            // then frontend will call `/create/oauth` with the same state parameter and
            // chosen settings (username, subscribe to newsletter), and handle navigation.
            let suggested_username = oauth_user.username.clone();

            DBFlow::OAuthPending {
                url: url.clone(),
                provider,
                user: oauth_user,
            }
            .insert_with_state(Duration::minutes(10), &redis, &state)
            .await
            .context("failed to insert pending OAuth flow for state")?;

            let mut redirect_url = url.clone();
            redirect_url
                .query_pairs_mut()
                .append_pair("state", &state)
                .append_pair(
                    "requires_dob",
                    &requires_dob(provider).to_string(),
                )
                .append_pair("username", &suggested_username);

            let redirect_url = redirect_url.to_string();
            Ok(HttpResponse::TemporaryRedirect()
                .append_header((LOCATION, &*redirect_url))
                .json(serde_json::json!({ "url": redirect_url })))
        }
    }
    .await;

    Ok(res?)
}

const OAUTH_PKCE_NAMESPACE: &str = "oauth_pkce:v1";
const LOGIN_CODE_NAMESPACE: &str = "login_code:v1";
const LOGIN_CODE_TTL_SECONDS: i64 = 60;
const OAUTH_FLOW_TTL_SECONDS: i64 = 30 * 60;

#[derive(Serialize, Deserialize)]
struct PendingLoginCode {
    user_id: DBUserId,
    code_challenge: String,
    include_app_session: bool,
}

#[derive(Deserialize, utoipa::ToSchema)]
struct ExchangeLoginCode {
    pub code: String,
    pub verifier: String,
}

/// Exchanges a one-time sign-in code for a session.
///
/// The code is single-use. It only succeeds for the PKCE verifier held by the
/// browser tab that started the flow, so a copied redirect URL cannot sign
/// someone else in.
#[utoipa::path(
    context_path = "/auth",
    tag = "auth",
    post,
    operation_id = "exchangeLoginCode",
    request_body = ExchangeLoginCode,
    responses(
        (status = 200, description = "Session issued", body = serde_json::Value),
        (status = 401, description = "Invalid sign-in code")
    )
)]
#[post("/code")]
pub async fn exchange_login_code(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    body: web::Json<ExchangeLoginCode>,
) -> Result<web::Json<AuthSession>, ApiError> {
    let pending = take_pending_login_code(&redis, &body.code)
        .await
        .internal_context("taking sign-in code")?;
    let Some(pending) = pending else {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials
        )));
    };

    let Some(challenge) = code_challenge_for_verifier(&body.verifier) else {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials
        )));
    };
    if !constant_time_eq(&challenge, &pending.code_challenge) {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials
        )));
    }

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;
    let session = issue_auth_sessions(
        req,
        pending.user_id,
        &mut transaction,
        &redis,
        pending.include_app_session,
    )
    .await
    .auth_context("exchanging sign-in code")?;
    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(web::Json(session))
}

fn is_s256_code_challenge(challenge: &str) -> bool {
    challenge.len() == 43
        && challenge.bytes().all(|byte| {
            matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_')
        })
}

fn is_login_code(code: &str) -> bool {
    let Some(body) = code.strip_prefix("mlc_") else {
        return false;
    };

    body.len() == 43 && body.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn code_challenge_for_verifier(verifier: &str) -> Option<String> {
    if !(43..=128).contains(&verifier.len()) {
        return None;
    }
    if !verifier.bytes().all(|byte| {
        matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~'
        )
    }) {
        return None;
    }

    let digest = Sha256::digest(verifier.as_bytes());
    Some(URL_SAFE_NO_PAD.encode(digest))
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }

    let mut diff = 0u8;
    for (left_byte, right_byte) in left.iter().zip(right.iter()) {
        diff |= left_byte ^ right_byte;
    }
    diff == 0
}

fn new_login_code() -> String {
    let body = ChaCha20Rng::from_rng(&mut rand::rng())
        .sample_iter(&Alphanumeric)
        .take(43)
        .map(char::from)
        .collect::<String>();
    format!("mlc_{body}")
}

async fn store_oauth_code_challenge(
    redis: &RedisPool,
    state: &str,
    challenge: &str,
) -> Result<(), AuthenticationError> {
    let mut connection = redis
        .connect()
        .await
        .context("connecting to redis to store oauth code challenge")?;
    let key = connection.key().entity(OAUTH_PKCE_NAMESPACE, state);
    connection
        .set(&key, challenge, Some(OAUTH_FLOW_TTL_SECONDS))
        .await
        .context("storing oauth code challenge")?;
    Ok(())
}

async fn take_oauth_code_challenge(
    redis: &RedisPool,
    state: &str,
) -> Result<Option<String>, AuthenticationError> {
    let mut connection = redis
        .connect()
        .await
        .context("connecting to redis to take oauth code challenge")?;
    let key = connection.key().entity(OAUTH_PKCE_NAMESPACE, state);
    let challenge: Option<String> = redis::cmd("GETDEL")
        .arg(&key)
        .query_async(&mut connection)
        .await
        .context("taking oauth code challenge")?;
    Ok(challenge.filter(|challenge| is_s256_code_challenge(challenge)))
}

async fn insert_pending_login_code(
    redis: &RedisPool,
    user_id: DBUserId,
    code_challenge: &str,
    include_app_session: bool,
) -> Result<String, AuthenticationError> {
    let code = new_login_code();
    let payload = serde_json::to_string(&PendingLoginCode {
        user_id,
        code_challenge: code_challenge.to_string(),
        include_app_session,
    })
    .context("encoding pending login code")?;
    let mut connection = redis
        .connect()
        .await
        .context("connecting to redis to store login code")?;
    let key = connection.key().entity(LOGIN_CODE_NAMESPACE, &code);
    connection
        .set(&key, payload, Some(LOGIN_CODE_TTL_SECONDS))
        .await
        .context("storing login code")?;
    Ok(code)
}

async fn take_pending_login_code(
    redis: &RedisPool,
    code: &str,
) -> anyhow::Result<Option<PendingLoginCode>> {
    if !is_login_code(code) {
        return Ok(None);
    }

    let mut connection = redis
        .connect()
        .await
        .context("connecting to redis to take login code")?;
    let key = connection.key().entity(LOGIN_CODE_NAMESPACE, code);
    let payload: Option<String> = redis::cmd("GETDEL")
        .arg(&key)
        .query_async(&mut connection)
        .await
        .context("taking login code")?;
    let Some(payload) = payload else {
        return Ok(None);
    };

    serde_json::from_str(&payload)
        .context("decoding pending login code")
        .map(Some)
}

fn requires_dob(provider: AuthProvider) -> bool {
    matches!(
        provider,
        AuthProvider::GitHub | AuthProvider::GitLab | AuthProvider::Steam
    )
}

fn requests_app_session(url: &Url) -> bool {
    url.query_pairs()
        .any(|(key, value)| key == "app_session" && value == "true")
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
struct NewOAuthAccount {
    // keep in sync with NewAccount
    #[validate(length(min = 1, max = 39), regex(path = *crate::util::validate::RE_URL_SAFE))]
    pub username: String,
    pub state: String,
    pub challenge: String,
    pub sign_up_newsletter: bool,
    #[serde(default)]
    pub account_consent: bool,
    #[serde(default)]
    pub app_session: bool,
}

fn validate_account_consent(account_consent: bool) -> Result<(), ApiError> {
    if account_consent {
        info!("account consent trigger, denying");
        return Err(ApiError::Request(anyhow!(
            "Sorry, something went wrong. Please try again"
        )));
    }

    Ok(())
}

async fn send_verify_email(
    email_queue: &EmailQueue,
    txn: &mut PgTransaction<'_>,
    redis: &RedisPool,
    user_id: DBUserId,
    email_address: String,
) -> Result<(), ApiError> {
    let mailbox: Mailbox = email_address
        .parse()
        .request_context("invalid email address!".to_string())?;

    let flow = DBFlow::ConfirmEmail {
        user_id,
        confirm_email: email_address,
    }
    .insert(Duration::hours(24), redis)
    .await
    .internal_context("storing email-verification flow in Redis")?;

    email_queue
        .send_one(
            txn,
            NotificationBody::VerifyEmail { flow },
            user_id,
            mailbox,
        )
        .await
        .api_context("sending account email")?
        .as_user_error()
        .api_context("validating email delivery status")?;

    Ok(())
}

/// Create account with OAuth.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "createOAuthAccount",
	responses(
		(status = 200, description = "OAuth account created", body = serde_json::Value),
		(status = 400, description = "Invalid input")
	)
)]
#[post("/create/oauth")]
pub async fn create_oauth_account(
    req: HttpRequest,
    db: Data<PgPool>,
    file_host: Data<dyn FileHost>,
    redis: Data<RedisPool>,
    email_queue: Data<EmailQueue>,
    web::Json(new_account): web::Json<NewOAuthAccount>,
) -> Result<HttpResponse, CreateAccountError> {
    new_account
        .validate()
        .map_err(|err| anyhow!(err))
        .request_context("validating request")?;

    validate_account_consent(new_account.account_consent)
        .api_context("validating account consent")?;

    if !check_turnstile(&req, &new_account.challenge, &redis)
        .await
        .api_context("checking captcha response")?
    {
        return Err(
            ApiError::Request(anyhow!("captcha validation failed")).into()
        );
    }

    let flow = DBFlow::get(&new_account.state, &redis)
        .await
        .internal_context("failed to fetch flow state")?
        .request_context("no flow for state")?;

    let DBFlow::OAuthPending {
        url: _url,
        provider,
        user,
    } = flow
    else {
        return Err(ApiError::Internal(anyhow!("invalid flow kind")).into());
    };

    if let Some(email) = &user.email {
        ensure_email_passes_gate(&redis, email)
            .await
            .api_context("validating email passes the signup gate")?;
    }

    let mut txn = db
        .begin()
        .await
        .internal_context("failed to begin transaction")?;

    let account_email = user.email.clone();

    let user_id = user
        .create_account(
            provider,
            &mut txn,
            &db,
            &**file_host,
            &redis,
            new_account.username,
            new_account.sign_up_newsletter,
        )
        .await?;

    if let Some(email_address) = account_email {
        // The address comes from the OAuth provider, so the user cannot correct
        // it here. A failed send shouldn't block signup: they can resend the
        // verification email once they're signed in.
        if let Err(error) = send_verify_email(
            &email_queue,
            &mut txn,
            &redis,
            user_id,
            email_address,
        )
        .await
        {
            warn!(%error, "failed to send OAuth signup verification email");
        }
    }

    let res = issue_auth_sessions(
        req,
        user_id,
        &mut txn,
        &redis,
        new_account.app_session,
    )
    .await
    .auth_context("authenticating API request")?;

    // Consumed only once the account is ready to commit, so a rejected username can be retried
    DBFlow::take(&new_account.state, &redis)
        .await
        .internal_context("failed to take flow state")?
        .request_context("flow state was already used")?;

    txn.commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::Ok().json(res))
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct DeleteAuthProvider {
    pub provider: AuthProvider,
}

type HmacSha256 = Hmac<Sha256>;

#[derive(Serialize, utoipa::ToSchema)]
pub struct DiscordCommunityLinkResponse {
    pub url: String,
}

#[derive(Serialize)]
struct DiscordCommunityHandoffPayload {
    v: u8,
    modrinth_user_id: String,
    discord_user_id: String,
    iat: i64,
    exp: i64,
    nonce: String,
}

/// Link Discord community.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    operation_id = "discordCommunityLink",
    responses(
        (status = 200, description = "Discord community bot handoff URL", body = DiscordCommunityLinkResponse),
        (status = 400, description = "Discord provider not linked"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = ["SESSION_ACCESS"]))
)]
#[post("/discord-community-link")]
pub async fn discord_community_link(
    req: HttpRequest,
    client: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<web::Json<DiscordCommunityLinkResponse>, ApiError> {
    if ENV.DISCORD_COMMUNITY_LINK_SECRET.is_empty()
        || ENV.DISCORD_COMMUNITY_BOT_HANDOFF_URL.is_empty()
    {
        return Err(ApiError::Internal(anyhow!(
            "discord community linking is not configured"
        )));
    }

    let db_user = get_full_user_from_headers(
        &req,
        &**client,
        &redis,
        &session_queue,
        Scopes::SESSION_ACCESS,
    )
    .await
    .auth_context("authenticating API request")?
    .1;

    let Some(discord_id) = db_user.discord_id else {
        return Err(ApiError::Request(anyhow!(
            "discord account is not linked"
        )));
    };

    let now = Utc::now().timestamp();
    let nonce = ChaCha20Rng::from_rng(&mut rand::rng())
        .sample_iter(&Alphanumeric)
        .take(32)
        .map(char::from)
        .collect::<String>();

    let payload = DiscordCommunityHandoffPayload {
        v: 1,
        modrinth_user_id: ariadne::ids::UserId::from(db_user.id).to_string(),
        discord_user_id: discord_id.to_string(),
        iat: now,
        exp: now + 600,
        nonce,
    };

    let payload_json = serde_json::to_vec(&payload).internal_context(
        "failed to serialize discord community handoff payload",
    )?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);

    let mut mac = HmacSha256::new_from_slice(
        ENV.DISCORD_COMMUNITY_LINK_SECRET.as_bytes(),
    )
    .internal_context("failed to initialize discord community link hmac")?;
    mac.update(payload_b64.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    let url = format!(
        "{}?payload={}&sig={}",
        ENV.DISCORD_COMMUNITY_BOT_HANDOFF_URL, payload_b64, sig,
    );

    Ok(web::Json(DiscordCommunityLinkResponse { url }))
}

/// Remove an auth provider.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    delete,
    operation_id = "deleteAuthProvider",
    responses(
        (status = 204, description = "Auth provider removed"),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = ["USER_AUTH_WRITE"]))
)]
#[delete("/provider")]
pub async fn delete_auth_provider(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    delete_provider: web::Json<DeleteAuthProvider>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    if user.auth_providers.is_none_or(|x| x.len() <= 1)
        && !user.has_password.unwrap_or(false)
    {
        return Err(ApiError::Request(anyhow!(
            "You must have another authentication method added to this account!",
        )));
    }

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    delete_provider
        .provider
        .update_user_id(user.id.into(), None, &mut transaction)
        .await
        .auth_context("updating database records for `delete_auth_provider`")?;

    if delete_provider.provider != AuthProvider::PayPal {
        NotificationBuilder {
            body: NotificationBody::AuthProviderRemoved {
                provider: delete_provider.provider.as_str().to_string(),
            },
        }
        .insert(user.id.into(), &mut transaction, &redis)
        .await
        .internal_context(
            "inserting database records for `delete_auth_provider`",
        )?;
    }

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;
    crate::database::models::DBUser::clear_caches(
        &[(user.id.into(), None)],
        &redis,
    )
    .await
    .internal_context("clearing cached data from Redis")?;

    Ok(HttpResponse::NoContent().finish())
}

pub async fn check_sendy_subscription(
    email: &str,
) -> Result<bool, AuthenticationError> {
    let url = &ENV.SENDY_URL;
    let id = &ENV.SENDY_LIST_ID;
    let api_key = &ENV.SENDY_API_KEY;

    if url.is_empty() || url == "none" {
        tracing::info!(
            "Sendy URL not set, returning false for subscription check"
        );
        return Ok(false);
    }

    let mut form = HashMap::new();
    form.insert("api_key", api_key.as_str());
    form.insert("email", email);
    form.insert("list_id", id.as_str());

    let response = HTTP_CLIENT
        .post(format!("{url}/api/subscribers/subscription-status.php"))
        .form(&form)
        .send()
        .await?
        .text()
        .await?;

    Ok(response.trim() == "Subscribed")
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct NewAccount {
    // keep in sync with NewOAuthAccount
    pub username: String,
    pub password: String,
    pub email: String,
    pub challenge: Option<String>,
    pub sign_up_newsletter: Option<bool>,
    #[serde(default)]
    pub account_consent: bool,
    #[serde(default)]
    pub app_session: bool,
}

#[derive(Debug, Validate)]
struct AccountRegisterFlow {
    #[validate(length(min = 1, max = 39), regex(path = *crate::util::validate::RE_URL_SAFE))]
    username: String,
    #[validate(length(min = 8, max = 256))]
    password: String,
    #[validate(email)]
    email: String,
    sign_up_newsletter: bool,
    app_session: bool,
}

#[derive(Debug)]
struct ReadyAccountRegisterFlow {
    inner: AccountRegisterFlow,
}

impl From<NewAccount> for AccountRegisterFlow {
    fn from(account: NewAccount) -> Self {
        Self {
            username: account.username,
            password: account.password,
            email: account.email,
            sign_up_newsletter: account.sign_up_newsletter.unwrap_or(false),
            app_session: account.app_session,
        }
    }
}

/// List entries are matched literally, unless they begin with `*.`, in which
/// case they match any subdomain of the remaining suffix.
fn matches_domain_entry(domain: &str, entry: &str) -> bool {
    let entry = entry.trim().to_ascii_lowercase();

    match entry.strip_prefix("*.") {
        Some(suffix) => domain
            .strip_suffix(suffix)
            .is_some_and(|subdomain| subdomain.ends_with('.')),
        None => entry == domain,
    }
}

fn domain_of(email: &str) -> Option<String> {
    email
        .rsplit_once('@')
        .map(|(_, domain)| domain.to_ascii_lowercase())
}

fn domain_matches_list(domain: &str, list: &[String]) -> bool {
    list.iter().any(|entry| matches_domain_entry(domain, entry))
}

/// Domains listed in `SKIP_EMAIL_CHECK_DOMAINS` bypass every email check,
/// including the blacklist.
fn email_checks_skipped(email: &str) -> bool {
    domain_of(email).is_some_and(|domain| {
        domain_matches_list(&domain, &ENV.SKIP_EMAIL_CHECK_DOMAINS)
    })
}

fn ensure_email_domain_is_not_blacklisted(email: &str) -> Result<(), ApiError> {
    let Some(domain) = domain_of(email) else {
        return Ok(());
    };

    if !domain_matches_list(&domain, &ENV.EMAIL_DOMAIN_BLACKLIST) {
        return Ok(());
    }

    info!(
        email.domain = domain.as_str(),
        "blacklisted email domain, denying",
    );

    Err(ApiError::Request(anyhow!(
        "This domain name may not be used ({domain})!"
    )))
}

/// Runs the UserCheck gate, which covers both password and OAuth signups.
async fn ensure_email_passes_gate(
    redis: &RedisPool,
    email: &str,
) -> Result<(), ApiError> {
    if email_checks_skipped(email) {
        return Ok(());
    }

    ensure_email_domain_is_not_blacklisted(email)?;

    let action = check_email_gate(redis, email)
        .await
        .request_context("checking email address")?;

    if action == DecisionAction::Block {
        return Err(ApiError::Request(gate_block_error()));
    }

    Ok(())
}

async fn ensure_email_is_usable(
    redis: &RedisPool,
    email: &str,
) -> Result<(), ApiError> {
    ensure_email_passes_gate(redis, email).await?;

    if email_checks_skipped(email) {
        return Ok(());
    }

    let result = check_email(redis, email)
        .await
        .request_context("checking email address")?;

    if matches!(
        result,
        neverbounce::VerificationResult::Invalid
            | neverbounce::VerificationResult::Disposable
    ) {
        return Err(ApiError::Request(email_check_error_generic()));
    }

    Ok(())
}

impl AccountRegisterFlow {
    async fn validate(
        self,
        transaction: &mut PgTransaction<'_>,
        redis: &RedisPool,
    ) -> Result<ReadyAccountRegisterFlow, CreateAccountError> {
        if let Err(err) = validator::Validate::validate(&self) {
            return Err(CreateAccountError::InvalidInput(
                validation_errors_to_string(err, None),
            ));
        }

        if crate::database::models::DBUser::get(
            &self.username,
            &mut *transaction,
            redis,
        )
        .await
        .internal_context("fetching existing user with username")?
        .is_some()
        {
            return Err(CreateAccountError::UsernameTaken);
        }

        let score =
            zxcvbn::zxcvbn(&self.password, &[&self.username, &self.email]);

        if score.score() < Score::Three {
            let feedback = score
                .feedback()
                .and_then(|x| x.warning())
                .map(|w| w.to_string());
            return Err(CreateAccountError::WeakPassword(feedback));
        }

        Ok(ReadyAccountRegisterFlow { inner: self })
    }
}

impl ReadyAccountRegisterFlow {
    async fn execute(
        self,
        req: HttpRequest,
        transaction: &mut PgTransaction<'_>,
        redis: &RedisPool,
        email_queue: &EmailQueue,
    ) -> Result<AuthSession, CreateAccountError> {
        let register_flow = self.inner;

        // Checked here rather than in `validate`, which `/create/validate` exposes
        // without a captcha and would otherwise reveal which emails are registered
        if !crate::database::models::DBUser::get_by_case_insensitive_email(
            &register_flow.email,
            &mut *transaction,
        )
        .await
        .internal_context("fetching existing user with email")?
        .is_empty()
        {
            return Err(CreateAccountError::DuplicateEmail);
        }

        let user_id = crate::database::models::generate_user_id(transaction)
            .await
            .internal_context("generating user ID")?;

        let hasher = Argon2::default();
        let salt = rand::random::<[u8; 16]>();
        let password_hash = hasher
            .hash_password_with_salt(register_flow.password.as_bytes(), &salt)
            .internal_context("hashing password")?
            .to_string();

        let insert_result = crate::database::models::DBUser {
            id: user_id,
            github_id: None,
            discord_id: None,
            gitlab_id: None,
            google_id: None,
            steam_id: None,
            microsoft_id: None,
            password: Some(password_hash),
            paypal_id: None,
            paypal_country: None,
            paypal_email: None,
            venmo_handle: None,
            stripe_customer_id: None,
            totp_secret: None,
            username: register_flow.username.clone(),
            email: Some(register_flow.email.clone()),
            email_verified: false,
            avatar_url: None,
            raw_avatar_url: None,
            bio: None,
            created: Utc::now(),
            role: Role::Developer.to_string(),
            badges: Badges::default(),
            campaign_pride_26: None,
            allow_friend_requests: true,
            is_subscribed_to_newsletter: register_flow.sign_up_newsletter,
            eligibility_verified_at: Some(Utc::now()),
            lock: None,
            restriction: None,
        }
        .insert(transaction)
        .await;
        match insert_result {
            Ok(()) => {}
            Err(err) => {
                if let sqlx::Error::Database(database_error) = &err {
                    match database_error.constraint() {
                        Some("username_unique" | "users_username_key") => {
                            return Err(CreateAccountError::UsernameTaken);
                        }
                        Some("email_unique" | "users_email_key") => {
                            return Err(CreateAccountError::DuplicateEmail);
                        }
                        _ => {}
                    }
                }

                return Err(ApiError::Internal(anyhow!(
                    "inserting registered user: {err}"
                ))
                .into());
            }
        }

        let res = issue_auth_sessions(
            req,
            user_id,
            transaction,
            redis,
            register_flow.app_session,
        )
        .await
        .auth_context("authenticating API request")?;

        send_verify_email(
            email_queue,
            transaction,
            redis,
            user_id,
            register_flow.email,
        )
        .await?;

        Ok(res)
    }
}

/// Validate password account creation.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "validateCreateAccountWithPassword",
    responses(
        (status = NO_CONTENT, description = "Account input is valid"),
        (status = 400, description = "Invalid input")
    )
)]
#[post("/create/validate")]
pub async fn validate_create_account_with_password(
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    new_account: web::Json<NewAccount>,
) -> Result<(), CreateAccountError> {
    let mut transaction = pool
        .begin()
        .await
        .internal_context("beginning transaction")?;

    AccountRegisterFlow::from(new_account.into_inner())
        .validate(&mut transaction, &redis)
        .await
        .map(drop)
}

/// Create account with a password.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "createAccountPassword",
	responses(
		(status = 200, description = "Account created", body = serde_json::Value),
		(status = 400, description = "Invalid input")
	)
)]
#[post("/create")]
pub async fn create_account_with_password(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    new_account: web::Json<NewAccount>,
    email: web::Data<EmailQueue>,
) -> Result<HttpResponse, CreateAccountError> {
    let new_account = new_account.into_inner();

    validate_account_consent(new_account.account_consent)
        .api_context("validating account consent")?;

    if !check_turnstile(
        &req,
        new_account.challenge.as_deref().unwrap_or(""),
        &redis,
    )
    .await
    .api_context("checking captcha response")?
    {
        return Err(
            ApiError::Request(anyhow!("captcha validation failed")).into()
        );
    }

    ensure_email_is_usable(&redis, &new_account.email)
        .await
        .api_context("validating email is usable")?;

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let ready_flow = AccountRegisterFlow::from(new_account)
        .validate(&mut transaction, &redis)
        .await?;

    let res = ready_flow
        .execute(req, &mut transaction, &redis, &email)
        .await?;
    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::Ok().json(res))
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct Login {
    #[serde(rename = "username")]
    pub username_or_email: String,
    pub password: String,
    pub challenge: String,
    #[serde(default)]
    pub app_session: bool,
}

/// Log in with a password.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "loginPassword",
	responses(
		(status = 200, description = "Login successful", body = serde_json::Value),
		(status = 401, description = "Invalid credentials")
	)
)]
#[post("/login")]
pub async fn login_password(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    login: web::Json<Login>,
) -> Result<HttpResponse, ApiError> {
    if !check_turnstile(&req, &login.challenge, &redis)
        .await
        .api_context("checking captcha response")?
    {
        return Err(ApiError::Request(anyhow!("captcha validation failed")));
    }

    let user = if let Some(user) = crate::database::models::DBUser::get(
        &login.username_or_email,
        &**pool,
        &redis,
    )
    .await
    .internal_context("fetching user from database")?
    {
        user
    } else {
        let user = crate::database::models::DBUser::get_by_email(
            &login.username_or_email,
            &**pool,
        )
        .await
        .internal_context("fetching user from database")?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)
        .auth_context("fetching user from database")?;

        crate::database::models::DBUser::get_id(user, &**pool, &redis)
            .await
            .internal_context("fetching user from database")?
            .ok_or_else(|| AuthenticationError::InvalidCredentials)
            .auth_context("fetching user from database")?
    };

    let hasher = Argon2::default();
    hasher
        .verify_password(
            login.password.as_bytes(),
            &PasswordHash::new(
                &user
                    .password
                    .ok_or_else(|| AuthenticationError::InvalidCredentials)
                    .auth_context("authenticating API request")?,
            )
            .internal_context("validating data")?,
        )
        .map_err(|_| AuthenticationError::InvalidCredentials)
        .auth_context("authenticating API request")?;

    if user.totp_secret.is_some() {
        let flow = DBFlow::Login2FA { user_id: user.id }
            .insert(Duration::minutes(30), &redis)
            .await
            .internal_context("inserting authentication flow into database")?;

        Ok(HttpResponse::Ok().json(serde_json::json!({
            "error": "2fa_required",
            "description": "2FA is required to complete this operation.",
            "flow": flow,
        })))
    } else {
        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;
        let res = issue_auth_sessions(
            req,
            user.id,
            &mut transaction,
            &redis,
            login.app_session,
        )
        .await
        .auth_context("authenticating API request")?;
        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;

        Ok(HttpResponse::Ok().json(res))
    }
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct Login2FA {
    pub code: String,
    pub flow: String,
    #[serde(default)]
    pub app_session: bool,
}

async fn validate_2fa_code(
    input: String,
    secret: String,
    allow_backup: bool,
    user_id: crate::database::models::DBUserId,
    redis: &RedisPool,
    transaction: &mut PgTransaction<'_>,
) -> Result<bool, AuthenticationError> {
    let totp = totp_rs::Builder::new()
        .with_algorithm(totp_rs::Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(
            totp_rs::Secret::try_from_base32(secret)
                .map_err(|_| AuthenticationError::InvalidCredentials)?,
        )
        .build()
        .map_err(|_| AuthenticationError::InvalidCredentials)?;

    const TOTP_NAMESPACE: &str = "used_totp:v4";
    // Outlives the 90 second window accepted by `with_skew(1)` with 30 second steps
    const TOTP_REPLAY_EXPIRY_SECS: i64 = 120;

    if totp.check_current(input.as_str()).is_some() {
        let mut conn = redis.connect().await?;
        let logical_key = format!("{}-{}", input, user_id.0);
        let key =
            conn.key()
                .with_slot(TOTP_NAMESPACE, &logical_key, &logical_key);

        let newly_used: Option<String> = redis::cmd("SET")
            .arg(&key)
            .arg("")
            .arg("NX")
            .arg("EX")
            .arg(TOTP_REPLAY_EXPIRY_SECS)
            .query_async(&mut conn)
            .await
            .context("marking TOTP code as used")?;

        if newly_used.is_none() {
            return Err(AuthenticationError::InvalidCredentials);
        }

        return Ok(true);
    }

    if !allow_backup {
        return Err(AuthenticationError::InvalidCredentials);
    }

    let Ok(code) = parse_base62(&input) else {
        return Ok(false);
    };

    let consumed = sqlx::query!(
        "
                    DELETE FROM user_backup_codes
                    WHERE user_id = $1 AND code = $2
                    ",
        user_id as crate::database::models::ids::DBUserId,
        code as i64,
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected()
        == 1;

    if consumed {
        crate::database::models::DBUser::clear_caches(
            &[(user_id, None)],
            redis,
        )
        .await?;
    }

    Ok(consumed)
}

/// Counts every attempt before validation so concurrent guesses can't race past the limit.
async fn two_factor_attempts_exceeded(
    counter: &str,
    redis: &RedisPool,
) -> Result<bool, AuthenticationError> {
    const TWO_FACTOR_ATTEMPTS_NAMESPACE: &str = "2fa_attempts:v1";
    const MAX_TWO_FACTOR_ATTEMPTS: i64 = 5;
    const TWO_FACTOR_ATTEMPTS_EXPIRY_SECS: i64 = 30 * 60;

    let mut conn = redis
        .connect()
        .await
        .context("connecting to redis to count 2FA attempts")?;
    let key = conn.key().entity(TWO_FACTOR_ATTEMPTS_NAMESPACE, counter);

    let (attempts,): (i64,) = redis::pipe()
        .atomic()
        .cmd("INCR")
        .arg(&key)
        .cmd("EXPIRE")
        .arg(&key)
        .arg(TWO_FACTOR_ATTEMPTS_EXPIRY_SECS)
        .arg("NX")
        .ignore()
        .query_async(&mut conn)
        .await
        .context("incrementing 2FA attempt counter")?;

    Ok(attempts > MAX_TWO_FACTOR_ATTEMPTS)
}

/// Complete login with 2FA.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "login2fa",
	responses(
		(status = 200, description = "2FA login successful", body = serde_json::Value),
		(status = 401, description = "Invalid credentials")
	)
)]
#[post("/login/2fa")]
pub async fn login_2fa(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    login: web::Json<Login2FA>,
) -> Result<HttpResponse, ApiError> {
    let flow = DBFlow::get(&login.flow, &redis)
        .await
        .internal_context("fetching login flow from Redis")?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)
        .auth_context("finding login flow")?;

    if let DBFlow::Login2FA { user_id } = flow {
        if two_factor_attempts_exceeded(&login.flow, &redis)
            .await
            .internal_context("counting 2FA login attempts")?
        {
            DBFlow::remove(&login.flow, &redis)
                .await
                .internal_context("removing authentication flow from Redis")?;

            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        let user =
            crate::database::models::DBUser::get_id(user_id, &**pool, &redis)
                .await
                .internal_context("fetching user from database")?
                .ok_or_else(|| AuthenticationError::InvalidCredentials)
                .auth_context("fetching user from database")?;

        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;
        if !validate_2fa_code(
            login.code.clone(),
            user.totp_secret
                .ok_or_else(|| AuthenticationError::InvalidCredentials)
                .auth_context("authenticating API request")?,
            true,
            user.id,
            &redis,
            &mut transaction,
        )
        .await
        .auth_context("authenticating API request")?
        {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }
        DBFlow::remove(&login.flow, &redis)
            .await
            .internal_context("removing authentication flow from Redis")?;

        let res = issue_auth_sessions(
            req,
            user_id,
            &mut transaction,
            &redis,
            login.app_session,
        )
        .await
        .auth_context("authenticating API request")?;
        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;

        Ok(HttpResponse::Ok().json(res))
    } else {
        Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )))
    }
}

/// Start 2FA setup.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "begin2faFlow",
	responses(
		(status = 200, description = "2FA secret generated", body = serde_json::Value),
		(status = 401, description = "Unauthorized")
	),
    security(("bearer_auth" = []))
)]
#[post("/2fa/get_secret")]
pub async fn begin_2fa_flow(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    if !user.has_totp.unwrap_or(false) {
        let string = totp_rs::Secret::generate();
        let encoded = string.to_base32();

        let flow = DBFlow::Initialize2FA {
            user_id: user.id.into(),
            secret: encoded.to_string(),
        }
        .insert(Duration::minutes(30), &redis)
        .await
        .internal_context("inserting database records for `begin_2fa_flow`")?;

        Ok(HttpResponse::Ok().json(serde_json::json!({
            "secret": encoded.to_string(),
            "flow": flow,
        })))
    } else {
        Err(ApiError::Request(anyhow!(
            "User already has 2FA enabled on their account!",
        )))
    }
}

/// Finish 2FA setup.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "finish2faFlow",
	responses(
		(status = 200, description = "2FA enabled", body = serde_json::Value),
		(status = 401, description = "Unauthorized")
	),
    security(("bearer_auth" = []))
)]
#[post("/2fa")]
pub async fn finish_2fa_flow(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    login: web::Json<Login2FA>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let flow = DBFlow::get(&login.flow, &redis)
        .await
        .internal_context("fetching 2FA initialization flow from Redis")?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)
        .auth_context("finding 2FA initialization flow")?;

    if let DBFlow::Initialize2FA { user_id, secret } = flow {
        let user = get_user_from_headers(
            &req,
            &**pool,
            &redis,
            &session_queue,
            Scopes::USER_AUTH_WRITE,
        )
        .await
        .auth_context("authenticating API request")?
        .user;

        if user.id != user_id.into() {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        if two_factor_attempts_exceeded(&login.flow, &redis)
            .await
            .internal_context("counting 2FA setup attempts")?
        {
            DBFlow::remove(&login.flow, &redis)
                .await
                .internal_context("removing 2FA initialization flow")?;

            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;

        if !validate_2fa_code(
            login.code.clone(),
            secret.clone(),
            false,
            user.id.into(),
            &redis,
            &mut transaction,
        )
        .await
        .auth_context("authenticating API request")?
        {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        DBFlow::remove(&login.flow, &redis)
            .await
            .internal_context("removing authentication flow from Redis")?;

        sqlx::query!(
            "
            UPDATE users
            SET totp_secret = $1
            WHERE (id = $2)
            ",
            secret,
            user_id as crate::database::models::ids::DBUserId,
        )
        .execute(&mut transaction)
        .await
        .internal_context("querying database for `finish_2fa_flow`")?;

        sqlx::query!(
            "
            DELETE FROM user_backup_codes
            WHERE user_id = $1
            ",
            user_id as crate::database::models::ids::DBUserId,
        )
        .execute(&mut transaction)
        .await
        .internal_context("querying database for `finish_2fa_flow`")?;

        let mut codes = Vec::new();

        for _ in 0..6 {
            let mut rng = ChaCha20Rng::from_rng(&mut rand::rng());
            let val = random_base62_rng(&mut rng, 11);

            sqlx::query!(
                "
                INSERT INTO user_backup_codes (
                    user_id, code
                )
                VALUES (
                    $1, $2
                )
                ",
                user_id as crate::database::models::ids::DBUserId,
                val as i64,
            )
            .execute(&mut transaction)
            .await
            .internal_context("querying database for `finish_2fa_flow`")?;

            codes.push(to_base62(val));
        }

        NotificationBuilder {
            body: NotificationBody::TwoFactorEnabled,
        }
        .insert(user.id.into(), &mut transaction, &redis)
        .await
        .internal_context("inserting database records for `finish_2fa_flow`")?;

        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        crate::database::models::DBUser::clear_caches(
            &[(user.id.into(), None)],
            &redis,
        )
        .await
        .internal_context("clearing cached data from Redis")?;

        Ok(HttpResponse::Ok().json(serde_json::json!({
            "backup_codes": codes,
        })))
    } else {
        Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )))
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct Remove2FA {
    pub code: String,
}

/// Remove 2FA.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    delete,
    operation_id = "remove2fa",
    responses(
        (status = 204, description = "2FA removed"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
#[delete("/2fa")]
pub async fn remove_2fa(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    login: web::Json<Remove2FA>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let (scopes, user) = get_user_record_from_bearer_token(
        &req,
        None,
        &**pool,
        &redis,
        &session_queue,
        false,
    )
    .await
    .auth_context("authenticating API request")?
    .ok_or_else(|| AuthenticationError::InvalidCredentials)
    .auth_context("authenticating API request")?;

    if !scopes.contains(Scopes::USER_AUTH_WRITE) {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )));
    }

    if two_factor_attempts_exceeded(&format!("remove-{}", user.id.0), &redis)
        .await
        .internal_context("counting 2FA removal attempts")?
    {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )));
    }

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    if !validate_2fa_code(
        login.code.clone(),
        user.totp_secret.request_context_with(|| {
            "user does not have 2FA enabled on the account!".to_string()
        })?,
        true,
        user.id,
        &redis,
        &mut transaction,
    )
    .await
    .auth_context("authenticating API request")?
    {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )));
    }

    DBUser::remove_2fa(user.id, &mut transaction)
        .await
        .internal_context("removing 2FA")?;

    NotificationBuilder {
        body: NotificationBody::TwoFactorRemoved,
    }
    .insert(user.id, &mut transaction, &redis)
    .await
    .internal_context("inserting database records for `remove_2fa`")?;

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;
    crate::database::models::DBUser::clear_caches(&[(user.id, None)], &redis)
        .await
        .internal_context("clearing cached data from Redis")?;

    Ok(HttpResponse::NoContent().finish())
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct ResetPassword {
    #[serde(rename = "username")]
    pub username_or_email: String,
    pub challenge: String,
}

/// Start password reset.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "resetPasswordBegin",
    responses(
        (status = 204, description = "Password reset email sent"),
        (status = 400, description = "Invalid input")
    )
)]
#[post("/password/reset")]
pub async fn reset_password_begin(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    reset_password: web::Json<ResetPassword>,
    email: web::Data<EmailQueue>,
) -> Result<HttpResponse, ApiError> {
    if !check_turnstile(&req, &reset_password.challenge, &redis)
        .await
        .api_context("checking captcha response")?
    {
        return Err(ApiError::Request(anyhow!("captcha validation failed")));
    }

    let mut txn = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let user =
        match crate::database::models::DBUser::get_by_case_insensitive_email(
            &reset_password.username_or_email,
            &mut txn,
        )
        .await
        .internal_context("fetching user from database")?[..]
        {
            [] => {
                // Try finding by username or ID
                crate::database::models::DBUser::get(
                    &reset_password.username_or_email,
                    &mut txn,
                    &redis,
                )
                .await
                .internal_context("fetching user from database")?
            }
            [user_id] => {
                // If there is only one user with the given email, ignoring case,
                // we can assume it's the user we want to reset the password for
                crate::database::models::DBUser::get_id(
                    user_id, &mut txn, &redis,
                )
                .await
                .internal_context("fetching user from database")?
            }
            _ => {
                // When several users use variations of the same email with
                // different cases, we cannot reliably tell which user should
                // receive the password reset email, so fall back to case sensitive
                // search to avoid spamming multiple users
                if let Some(user_id) =
                    crate::database::models::DBUser::get_by_email(
                        &reset_password.username_or_email,
                        &mut txn,
                    )
                    .await
                    .internal_context("fetching password-reset user by email")?
                {
                    crate::database::models::DBUser::get_id(
                        user_id, &mut txn, &redis,
                    )
                    .await
                    .internal_context("fetching password-reset user by ID")?
                } else {
                    None
                }
            }
        };

    if let Some(DBUser {
        id: user_id,
        email: Some(user_email),
        ..
    }) = user.filter(|user| !user.is_locked())
        && let Ok(mailbox) = user_email.parse()
    {
        let flow = DBFlow::ForgotPassword {
            user_id,
            email: user_email,
        }
        .insert(Duration::hours(24), &redis)
        .await
        .internal_context("inserting authentication flow into database")?;

        email
            .send_one(
                &mut txn,
                NotificationBody::ResetPassword { flow },
                user_id,
                mailbox,
            )
            .await
            .api_context("sending account email")?
            .as_user_error()
            .api_context("validating email delivery status")?;
    }

    txn.commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::Ok().finish())
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct ChangePassword {
    pub flow: Option<String>,
    pub old_password: Option<String>,
    #[validate(length(min = 8, max = 256))]
    pub new_password: Option<String>,
}

/// Change password.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    patch,
    operation_id = "changePassword",
    responses(
        (status = 204, description = "Password changed"),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
#[patch("/password")]
pub async fn change_password(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    change_password: web::Json<ChangePassword>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    change_password
        .validate()
        .request_context("validating request")?;

    let user = if let Some(flow) = &change_password.flow {
        let flow = DBFlow::get(flow, &redis)
            .await
            .internal_context("fetching password-reset flow from Redis")?;

        let (user_id, flow_email, allow_locked) = match flow {
            Some(DBFlow::ForgotPassword { user_id, email }) => {
                (user_id, email, false)
            }
            Some(DBFlow::ForcedPasswordReset { user_id, email }) => {
                (user_id, email, true)
            }
            _ => {
                return Err(ApiError::Auth(anyhow!(
                    "The password change flow code is invalid or has expired. Did you copy it promptly and correctly?",
                )));
            }
        };

        let user = DBUser::get_id(user_id, &**pool, &redis)
            .await
            .internal_context("fetching user from database")?
            .ok_or_else(|| AuthenticationError::InvalidCredentials)
            .auth_context("fetching user from database")?;

        if user.email.as_deref() != Some(flow_email.as_str()) {
            return Err(ApiError::Auth(anyhow!(
                "The password change flow code is invalid or has expired. Did you copy it promptly and correctly?",
            )));
        }

        if user.is_locked() && !allow_locked {
            return Err(ApiError::Auth(
                AuthenticationError::AccountLocked.into(),
            ));
        }

        Some(user)
    } else {
        None
    };

    let user = if let Some(user) = user {
        user
    } else {
        require_privileged_token(&req, &**pool, &redis)
            .await
            .api_context("checking privileged token age")?;

        let (scopes, user) = get_user_record_from_bearer_token(
            &req,
            None,
            &**pool,
            &redis,
            &session_queue,
            false,
        )
        .await
        .auth_context("authenticating API request")?
        .ok_or_else(|| AuthenticationError::InvalidCredentials)
        .auth_context("authenticating API request")?;

        if !scopes.contains(Scopes::USER_AUTH_WRITE) {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        if let Some(pass) = user.password.as_ref() {
            let old_password = change_password
                .old_password
                .as_ref()
                .auth_context_with(|| {
                    "you must specify the old password to change your password!"
                        .to_string()
                })?;

            let hasher = Argon2::default();
            hasher
                .verify_password(
                    old_password.as_bytes(),
                    &PasswordHash::new(pass)
                        .internal_context("validating data")?,
                )
                .map_err(|_| AuthenticationError::InvalidCredentials)
                .auth_context("verifying old password")?;
        }

        user
    };

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let update_password = if let Some(new_password) =
        &change_password.new_password
    {
        let score = zxcvbn::zxcvbn(
            new_password,
            &[&user.username, &user.email.clone().unwrap_or_default()],
        );

        if score.score() < Score::Three {
            let report = score
                .feedback()
                .and_then(|feedback| feedback.warning())
                .map_or_else(
                    || {
                        anyhow!(
                            "Specified password is too weak! Please improve its strength."
                        )
                    },
                    |feedback| anyhow!("Password too weak: {feedback}"),
                );
            return Err(ApiError::Request(report));
        }

        let hasher = Argon2::default();
        let salt = rand::random::<[u8; 16]>();
        let password_hash = hasher
            .hash_password_with_salt(new_password.as_bytes(), &salt)
            .internal_context("hashing password")?
            .to_string();

        Some(password_hash)
    } else {
        if !(user.github_id.is_some()
            || user.gitlab_id.is_some()
            || user.microsoft_id.is_some()
            || user.google_id.is_some()
            || user.steam_id.is_some()
            || user.discord_id.is_some())
        {
            return Err(ApiError::Request(anyhow!(
                "You must have another authentication method added to remove password authentication!",
            )));
        }

        None
    };

    sqlx::query!(
        "
        UPDATE users
        SET password = $1
        WHERE (id = $2)
        ",
        update_password,
        user.id as crate::database::models::ids::DBUserId,
    )
    .execute(&mut transaction)
    .await
    .internal_context("updating database records for `change_password`")?;

    let keep_session = match change_password.flow {
        Some(_) => None,
        None => Some(
            extract_authorization_header(&req)
                .auth_context("authenticating API request")?,
        ),
    };

    let revoked_sessions =
        DBSession::remove_all_for_user(user.id, keep_session, &mut transaction)
            .await
            .internal_context("revoking user sessions")?;

    crate::database::models::oauth_token_item::DBOAuthAccessToken::remove_all_for_user(
        user.id,
        &mut transaction,
    )
    .await
    .internal_context("revoking user oauth access tokens")?;

    if let Some(flow) = &change_password.flow {
        DBFlow::remove(flow, &redis)
            .await
            .internal_context("removing authentication flow from Redis")?;
    }

    if update_password.is_some() {
        NotificationBuilder {
            body: NotificationBody::PasswordChanged,
        }
        .insert(user.id, &mut transaction, &redis)
        .await
        .internal_context("inserting database records for `change_password`")?;
    } else {
        NotificationBuilder {
            body: NotificationBody::PasswordRemoved,
        }
        .insert(user.id, &mut transaction, &redis)
        .await
        .internal_context("inserting database records for `change_password`")?;
    }

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;
    crate::database::models::DBUser::clear_caches(&[(user.id, None)], &redis)
        .await
        .internal_context("clearing cached data from Redis")?;
    DBSession::clear_user_sessions_cache(user.id, revoked_sessions, &redis)
        .await
        .internal_context("clearing session cache")?;

    Ok(HttpResponse::Ok().finish())
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct SetEmail {
    #[validate(email)]
    pub email: String,
}

const PENDING_EMAIL_CHANGE_NAMESPACE: &str = "pending_email_change:v1";
const EMAIL_CONFIRMATION_EXPIRY_HOURS: i64 = 24;

/// The newest email change a user requested. Only the confirmation link in `flow`
/// may replace the account email, so older links can't undo a later change.
#[derive(Serialize, Deserialize)]
struct PendingEmailChange {
    flow: String,
    email: String,
}

/// Creates a confirmation link for `email` and records it as the user's only valid pending change.
async fn request_email_change(
    user_id: DBUserId,
    email: &str,
    redis: &RedisPool,
) -> anyhow::Result<String> {
    let expiry = Duration::hours(EMAIL_CONFIRMATION_EXPIRY_HOURS);
    let flow = DBFlow::ConfirmEmail {
        user_id,
        confirm_email: email.to_owned(),
    }
    .insert(expiry, redis)
    .await
    .context("inserting email confirmation flow")?;

    let mut conn = redis
        .connect()
        .await
        .context("connecting to redis to store pending email change")?;
    let key = conn.key().entity(PENDING_EMAIL_CHANGE_NAMESPACE, user_id.0);
    conn.set_serialized(
        &key,
        PendingEmailChange {
            flow: flow.clone(),
            email: email.to_owned(),
        },
        Some(expiry.num_seconds()),
    )
    .await
    .context("storing pending email change")?;

    Ok(flow)
}

async fn get_pending_email_change(
    user_id: DBUserId,
    redis: &RedisPool,
) -> anyhow::Result<Option<PendingEmailChange>> {
    let mut conn = redis
        .connect()
        .await
        .context("connecting to redis to fetch pending email change")?;
    let key = conn.key().entity(PENDING_EMAIL_CHANGE_NAMESPACE, user_id.0);
    conn.get_deserialized(&key)
        .await
        .context("fetching pending email change")
}

async fn clear_pending_email_change(
    user_id: DBUserId,
    redis: &RedisPool,
) -> anyhow::Result<()> {
    let mut conn = redis
        .connect()
        .await
        .context("connecting to redis to clear pending email change")?;
    let key = conn.key().entity(PENDING_EMAIL_CHANGE_NAMESPACE, user_id.0);
    conn.delete(&key)
        .await
        .context("clearing pending email change")
}

/// Set email address.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    patch,
    operation_id = "setEmail",
    responses(
        (status = 204, description = "Email set"),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
#[patch("/email")]
pub async fn set_email(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    email_address: web::Json<SetEmail>,
    email: web::Data<EmailQueue>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    email_address
        .0
        .validate()
        .request_context("validating request")?;

    let mailbox: Mailbox = email_address
        .email
        .parse()
        .request_context("invalid email address!".to_string())?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    if !crate::database::models::DBUser::get_by_case_insensitive_email(
        &email_address.email,
        &**pool,
    )
    .await
    .internal_context("fetching user from database")?
    .is_empty()
    {
        return Err(ApiError::Request(anyhow!(
            "Email is already registered on Modrinth! Try 'Forgot password' in incognito to access and delete your other account.",
        )));
    }

    ensure_email_is_usable(&redis, &email_address.email)
        .await
        .api_context("validating email is usable")?;

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    // The account email is only replaced once the new address is verified in `verify_email`
    let flow =
        request_email_change(user.id.into(), &email_address.email, &redis)
            .await
            .internal_context("inserting database records for `set_email`")?;

    email
        .send_one(
            &mut transaction,
            NotificationBody::VerifyEmail { flow },
            user.id.into(),
            mailbox,
        )
        .await
        .api_context("sending account email")?
        .as_user_error()
        .api_context("validating email delivery status")?;

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::Ok().finish())
}

/// Resend verification email.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "resendVerifyEmail",
    responses(
        (status = 204, description = "Verification email resent"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
#[post("/email/resend_verify")]
pub async fn resend_verify_email(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
    email: web::Data<EmailQueue>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let pending_change = get_pending_email_change(user.id.into(), &redis)
        .await
        .internal_context("fetching pending email change")?;

    let (email_address, flow) = if let Some(pending_change) = pending_change {
        let flow =
            request_email_change(user.id.into(), &pending_change.email, &redis)
                .await
                .internal_context(
                    "inserting database records for `resend_verify_email`",
                )?;
        (pending_change.email, flow)
    } else {
        let Some(email_address) = user.email else {
            return Err(ApiError::Request(anyhow!(
                "User does not have an email.",
            )));
        };

        if user.email_verified.unwrap_or(false) {
            return Err(ApiError::Request(anyhow!(
                "User email is already verified!",
            )));
        }

        let flow = DBFlow::ConfirmEmail {
            user_id: user.id.into(),
            confirm_email: email_address.clone(),
        }
        .insert(Duration::hours(EMAIL_CONFIRMATION_EXPIRY_HOURS), &redis)
        .await
        .internal_context(
            "inserting database records for `resend_verify_email`",
        )?;
        (email_address, flow)
    };

    let mailbox: Mailbox = email_address
        .parse()
        .request_context("invalid email address!".to_string())?;

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    email
        .send_one(
            &mut transaction,
            NotificationBody::VerifyEmail { flow },
            user.id.into(),
            mailbox,
        )
        .await
        .api_context("sending account email")?
        .as_user_error()
        .api_context("validating email delivery status")?;

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::NoContent().finish())
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct VerifyEmail {
    pub flow: String,
}

/// Verify email address.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "verifyEmail",
    responses(
        (status = 204, description = "Email verified"),
        (status = 400, description = "Invalid input")
    )
)]
#[post("/email/verify")]
pub async fn verify_email(
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    email: web::Json<VerifyEmail>,
    stripe_client: Data<stripe::Client>,
) -> Result<HttpResponse, ApiError> {
    let flow = DBFlow::get(&email.flow, &redis)
        .await
        .internal_context("fetching email-verification flow from Redis")?;

    if let Some(DBFlow::ConfirmEmail {
        user_id,
        confirm_email,
    }) = flow
    {
        let user =
            crate::database::models::DBUser::get_id(user_id, &**pool, &redis)
                .await
                .internal_context("fetching user from database")?
                .ok_or_else(|| AuthenticationError::InvalidCredentials)
                .auth_context("fetching user from database")?;

        let email_changed = user.email.as_ref() != Some(&confirm_email);

        if email_changed {
            let is_latest_change = get_pending_email_change(user.id, &redis)
                .await
                .internal_context("fetching pending email change")?
                .is_some_and(|pending| pending.flow == email.flow);

            if !is_latest_change {
                return Err(ApiError::Request(anyhow!(
                    "this verification link is no longer valid, request a new one from your account settings"
                )));
            }
        }

        let email_taken =
            crate::database::models::DBUser::get_by_case_insensitive_email(
                &confirm_email,
                &**pool,
            )
            .await
            .internal_context("fetching user from database")?
            .into_iter()
            .any(|id| id != user.id);

        if email_taken {
            return Err(ApiError::Request(anyhow!(
                "Email is already registered on Modrinth! Try 'Forgot password' in incognito to access and delete your other account.",
            )));
        }

        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;

        sqlx::query!(
            "
            UPDATE users
            SET email = $1, email_verified = TRUE
            WHERE (id = $2)
            ",
            confirm_email,
            user.id as crate::database::models::ids::DBUserId,
        )
        .execute(&mut transaction)
        .await
        .internal_context("querying database for `verify_email`")?;

        if email_changed && let Some(old_email) = user.email.clone() {
            NotificationBuilder {
                body: NotificationBody::EmailChanged {
                    new_email: confirm_email.clone(),
                    to_email: old_email,
                },
            }
            .insert(user.id, &mut transaction, &redis)
            .await
            .internal_context(
                "inserting database records for `verify_email`",
            )?;
        }

        if email_changed
            && let Some(customer_id) = user
                .stripe_customer_id
                .as_ref()
                .and_then(|x| stripe_shared::CustomerId::from_str(x).ok())
        {
            stripe_core::customer::UpdateCustomer::new(customer_id)
                .email(confirm_email.as_str())
                .send(&**stripe_client)
                .await
                .stripe_context("communicating with payment provider")?;
        }

        DBFlow::remove(&email.flow, &redis)
            .await
            .internal_context("removing authentication flow from Redis")?;
        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        crate::database::models::DBUser::clear_caches(
            &[(user.id, None)],
            &redis,
        )
        .await
        .internal_context("clearing cached data from Redis")?;

        if email_changed {
            clear_pending_email_change(user.id, &redis)
                .await
                .internal_context("clearing pending email change")?;
        }

        Ok(HttpResponse::NoContent().finish())
    } else {
        Err(ApiError::Request(anyhow!(
            "Flow does not exist. Try re-requesting the verification link.",
        )))
    }
}

/// Subscribe to the newsletter.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "subscribeNewsletter",
    responses(
        (status = 204, description = "Newsletter subscription toggled"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
#[post("/email/subscribe")]
pub async fn subscribe_newsletter(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    sqlx::query!(
        "
        UPDATE users
        SET is_subscribed_to_newsletter = TRUE
        WHERE id = $1
        ",
        user.id.0 as i64,
    )
    .execute(&**pool)
    .await
    .internal_context("querying database for `subscribe_newsletter`")?;

    crate::database::models::DBUser::clear_caches(
        &[(user.id.into(), None)],
        &redis,
    )
    .await
    .internal_context("clearing cached data from Redis")?;

    Ok(HttpResponse::NoContent().finish())
}

/// Get newsletter subscription status.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    get,
	operation_id = "getNewsletterSubscriptionStatus",
	responses(
		(status = 200, description = "Subscription status", body = serde_json::Value),
		(status = 401, description = "Unauthorized")
	),
    security(("bearer_auth" = []))
)]
#[get("/email/subscribe")]
pub async fn get_newsletter_subscription_status(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let user = get_full_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_READ,
    )
    .await
    .auth_context("authenticating API request")?
    .1;

    let is_subscribed = user.is_subscribed_to_newsletter
        || if let Some(email) = user.email {
            check_sendy_subscription(&email)
                .await
                .auth_context("authenticating API request")?
        } else {
            false
        };

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "subscribed": is_subscribed
    })))
}

const MAX_PASSKEYS_PER_USER: usize = 20;

#[derive(Serialize, utoipa::ToSchema)]
pub struct RegisterPasskeyResponse {
    #[schema(value_type = Object)]
    pub options: CreationChallengeResponse,
    pub flow: String,
}

/// Start passkey registration.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "registerPasskeyStart",
    responses(
        (status = 200, description = "Passkey registration challenge created", body = RegisterPasskeyResponse),
        (status = 401, description = "Invalid credentials")
    ),
    security(("bearer_auth" = []))
)]
#[post("/passkey/register/start")]
pub async fn register_passkey_start(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
    webauthn: Data<Webauthn>,
) -> Result<web::Json<RegisterPasskeyResponse>, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    // Get currently registered credentials, so an authenticator knows not to register
    // duplicate credentials
    let excluded_credentials = DBPasskey::get_for_user(user.id.into(), &**pool)
        .await
        .internal_context("failed to fetch passkeys for user")?
        .into_iter()
        .map(|cred| CredentialID::from(cred.credential_id))
        .collect::<Vec<_>>();

    if excluded_credentials.len() >= MAX_PASSKEYS_PER_USER {
        return Err(ApiError::Request(anyhow!(
            "maximum of {MAX_PASSKEYS_PER_USER} passkeys per user reached"
        )));
    }

    // Doesn't have to be a real UUID as long as it's unique
    let user_uuid = Uuid::from_u128(user.id.0 as u128);
    // Confusingly named in library and specs, but since we already use the username as the display
    // name, using the email as normal name is better, the Webauthn specs state:
    // "It is intended only for display, i.e., aiding the user in determining the difference
    // between user accounts with similar displayNames."
    let name = user.email.as_deref().unwrap_or(&user.username);
    let (mut ccr, reg_state) = webauthn
        .start_passkey_registration(
            user_uuid,
            name,
            &user.username,
            Some(excluded_credentials),
        )
        .internal_context("failed to start passkey registration")?;

    // This is not ideal, but webauthn-rs doesn't expose anything that allows us to force a resident
    // key. And since we are implementing a one-click login flow without input of a username,
    // we have to require a resident key, since this is a prerequisite for a discoverable
    // credential. The default of this library is "discouraged", which does not match our use case.
    // In the future this can be set to "preferred" if 2FA using a security key is implemented.
    if let Some(ref mut auth_sel) = ccr.public_key.authenticator_selection {
        auth_sel.resident_key =
            Some(webauthn_rs_proto::ResidentKeyRequirement::Required);
        auth_sel.require_resident_key = true;
    }

    let flow = DBFlow::RegisterPasskey {
        user_id: user.id.into(),
        state: reg_state,
    }
    .insert(Duration::minutes(30), &redis)
    .await
    .internal_context("failed to store passkey registration flow")?;

    Ok(web::Json(RegisterPasskeyResponse { options: ccr, flow }))
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct RegisterPasskeyFinish {
    pub flow: String,
    #[validate(length(min = 1, max = 255))]
    pub name: String,
    #[schema(value_type = Object)]
    pub credential: RegisterPublicKeyCredential,
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct PasskeyResponse {
    pub id: PasskeyId,
    pub name: String,
    pub created_at: chrono::DateTime<Utc>,
    pub last_used: Option<chrono::DateTime<Utc>>,
}

/// Finish passkey registration.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "registerPasskeyFinish",
    responses(
        (status = 201, description = "Passkey registered", body = PasskeyResponse),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Invalid credentials")
    ),
    security(("bearer_auth" = []))
)]
#[post("/passkey/register/finish")]
pub async fn register_passkey_finish(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
    webauthn: Data<Webauthn>,
    response: web::Json<RegisterPasskeyFinish>,
) -> Result<(web::Json<PasskeyResponse>, StatusCode), ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    response
        .validate()
        .map_err(|err| anyhow!(err))
        .request_context("validating request")?;

    let db_user_id: DBUserId = user.id.into();
    let flow = DBFlow::take(&response.flow, &redis)
        .await
        .internal_context("taking passkey registration flow")?;
    if let Some(DBFlow::RegisterPasskey { user_id, state }) = flow {
        if user_id != db_user_id {
            return Err(ApiError::Auth(anyhow!(
                AuthenticationError::InvalidCredentials,
            )));
        }

        let result = webauthn
            .finish_passkey_registration(&response.credential, &state)
            .request_context("failed to finish passkey registration")?;

        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;

        let existing_passkeys =
            DBPasskey::get_for_user(db_user_id, &mut transaction)
                .await
                .internal_context("failed to fetch passkeys for user")?;
        if existing_passkeys.len() >= MAX_PASSKEYS_PER_USER {
            return Err(ApiError::Request(anyhow!(
                "maximum of {MAX_PASSKEYS_PER_USER} passkeys per user reached"
            )));
        }

        let passkey_id =
            crate::database::models::generate_passkey_id(&mut transaction)
                .await
                .internal_context("failed to generate passkey id")?;

        let passkey = DBPasskey {
            id: passkey_id,
            user_id: db_user_id,
            name: response.name.clone(),
            credential_id: result.cred_id().to_vec(),
            passkey: result,
            created_at: Utc::now(),
            last_used: None,
        };
        passkey
            .insert(&mut transaction)
            .await
            .internal_context("failed to create passkey object")?;

        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        Ok((
            web::Json(PasskeyResponse {
                id: passkey.id.into(),
                name: passkey.name,
                created_at: passkey.created_at,
                last_used: passkey.last_used,
            }),
            StatusCode::CREATED,
        ))
    } else {
        Err(ApiError::Request(anyhow!(
            "flow does not exist. try restarting the passkey registration process"
        )))
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct AuthenticatePasskeyResponse {
    #[schema(value_type = Object)]
    pub options: RequestChallengeResponse,
    pub flow: String,
}

/// Start passkey authentication.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
    operation_id = "authenticatePasskeyStart",
    responses(
        (status = 200, description = "Passkey authentication challenge created", body = AuthenticatePasskeyResponse)
    )
)]
#[post("/passkey/start")]
pub async fn authenticate_passkey_start(
    redis: Data<RedisPool>,
    webauthn: Data<Webauthn>,
) -> Result<web::Json<AuthenticatePasskeyResponse>, ApiError> {
    let (mut ccr, auth_state) = webauthn
        .start_discoverable_authentication()
        .internal_context("failed to start passkey authentication")?;

    // Webauthn-rs implements discoverable credentials as if they will only ever be used with
    // conditional UI, but as their own documentation says this has poor UX due to browser and OS
    // implementation. So we use a button, but that means mediation must be set to "required".
    // We use none since the enum only supports conditional, and the default is required.
    ccr.mediation = None;

    let flow = DBFlow::AuthenticatePasskey { state: auth_state }
        .insert(Duration::minutes(30), &redis)
        .await
        .internal_context("failed to store passkey authentication flow")?;

    Ok(web::Json(AuthenticatePasskeyResponse {
        options: ccr,
        flow,
    }))
}

#[derive(Deserialize, utoipa::ToSchema)]
pub struct AuthenticatePasskeyFinish {
    pub flow: String,
    #[schema(value_type = Object)]
    pub credential: PublicKeyCredential,
    #[serde(default)]
    pub app_session: bool,
}

/// Finish passkey authentication.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    post,
	operation_id = "authenticatePasskeyFinish",
	responses(
		(status = 200, description = "Passkey authentication successful", body = serde_json::Value),
		(status = 400, description = "Invalid input")
	)
)]
#[post("/passkey/finish")]
pub async fn authenticate_passkey_finish(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    webauthn: Data<Webauthn>,
    response: web::Json<AuthenticatePasskeyFinish>,
) -> Result<web::Json<AuthSession>, ApiError> {
    let flow = DBFlow::take(&response.flow, &redis)
        .await
        .internal_context("taking passkey authentication flow")?;

    if let Some(DBFlow::AuthenticatePasskey { state }) = flow {
        let credential_id = response.credential.get_credential_id();
        let db_passkey =
            DBPasskey::get_by_credential_id(credential_id, &**pool)
                .await
                .internal_context("failed to fetch passkey")?
                .request_context_with(|| "passkey not found")?;

        let mut transaction = pool
            .begin()
            .await
            .internal_context("failed to begin transaction")?;

        let auth_result = match webauthn.finish_discoverable_authentication(
            &response.credential,
            state,
            &[DiscoverableKey::from(&db_passkey.passkey)],
        ) {
            Ok(r) => r,
            Err(WebauthnError::CredentialPossibleCompromise) => {
                DBPasskey::remove(db_passkey.id, &mut transaction)
                    .await
                    .internal_context("failed to remove compromised passkey")?;

                // Log out all sessions
                let sessions = DBSession::remove_all_for_user(
                    db_passkey.user_id,
                    None,
                    &mut transaction,
                )
                .await
                .internal_context("failed to invalidate user sessions")?;
                transaction
                    .commit()
                    .await
                    .internal_context("committing database transaction")?;
                DBSession::clear_user_sessions_cache(
                    db_passkey.user_id,
                    sessions,
                    &redis,
                )
                .await
                .internal_context("failed to clear user session cache")?;

                return Err(ApiError::Request(anyhow!(
                    "the credential may have been compromised and has been invalidated, please try another login method"
                )));
            }
            Err(e) => return Err(ApiError::Request(anyhow::Error::from(e))),
        };

        let mut updated_passkey = db_passkey.passkey;
        updated_passkey.update_credential(&auth_result);

        let updated = DBPasskey::update_after_auth(
            db_passkey.id,
            updated_passkey,
            &mut transaction,
        )
        .await
        .internal_context("failed to update passkey")?;
        if !updated {
            return Err(ApiError::Internal(anyhow!(
                "failed to update passkey information"
            )));
        }

        let res = issue_auth_sessions(
            req,
            db_passkey.user_id,
            &mut transaction,
            &redis,
            response.app_session,
        )
        .await
        .auth_context("authenticating API request")?;

        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;
        Ok(web::Json(res))
    } else {
        Err(ApiError::Request(anyhow!(
            "flow does not exist. try restarting the passkey authentication process"
        )))
    }
}

/// List passkeys.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    get,
    operation_id = "listPasskeys",
    responses(
        (status = 200, description = "List of passkeys", body = [PasskeyResponse]),
        (status = 401, description = "Invalid credentials")
    ),
    security(("bearer_auth" = []))
)]
#[get("/passkey")]
pub async fn list_passkeys(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<web::Json<Vec<PasskeyResponse>>, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let passkeys = DBPasskey::get_for_user(user.id.into(), &**pool)
        .await
        .internal_context("failed to fetch passkeys")?
        .into_iter()
        .map(|p| PasskeyResponse {
            id: p.id.into(),
            name: p.name,
            created_at: p.created_at,
            last_used: p.last_used,
        })
        .collect::<Vec<_>>();

    Ok(web::Json(passkeys))
}

#[derive(Deserialize, Validate, utoipa::ToSchema)]
pub struct RenamePasskey {
    #[validate(length(min = 1, max = 255))]
    pub name: String,
}

/// Rename a passkey.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    patch,
    operation_id = "renamePasskey",
    responses(
        (status = 204, description = "Passkey renamed"),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Invalid credentials")
    ),
    security(("bearer_auth" = []))
)]
#[patch("/passkey/{id}")]
pub async fn rename_passkey(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
    info: web::Path<(String,)>,
    body: web::Json<RenamePasskey>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    body.validate()
        .map_err(|err| anyhow!(err))
        .request_context("validating request")?;

    let id = DBPasskeyId(
        parse_base62(&info.into_inner().0)
            .request_context("invalid passkey id")? as i64,
    );

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let found =
        DBPasskey::rename(id, user.id.into(), &body.name, &mut transaction)
            .await
            .internal_context("failed to rename passkey")?;
    if !found {
        return Err(ApiError::NotFound(anyhow!("resource not found")));
    }

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;
    Ok(HttpResponse::NoContent().finish())
}

/// Delete a passkey.
#[utoipa::path(
	context_path = "/auth",
	tag = "auth",
    delete,
    operation_id = "deletePasskey",
    responses(
        (status = 204, description = "Passkey deleted"),
        (status = 401, description = "Invalid credentials")
    ),
    security(("bearer_auth" = []))
)]
#[delete("/passkey/{id}")]
pub async fn delete_passkey(
    req: HttpRequest,
    pool: Data<PgPool>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
    info: web::Path<(String,)>,
) -> Result<HttpResponse, ApiError> {
    require_privileged_token(&req, &**pool, &redis)
        .await
        .api_context("checking privileged token age")?;

    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_AUTH_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let id = DBPasskeyId(
        parse_base62(&info.into_inner().0)
            .request_context("invalid passkey id")? as i64,
    );

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    let found =
        DBPasskey::remove_for_user(id, user.id.into(), &mut transaction)
            .await
            .internal_context("failed to delete passkey")?;
    if !found {
        return Err(ApiError::NotFound(anyhow!("resource not found")));
    }

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;
    Ok(HttpResponse::NoContent().finish())
}

#[cfg(test)]
mod login_code_tests {
    use super::code_challenge_for_verifier;

    #[test]
    fn s256_matches_rfc7636_example() {
        let challenge = code_challenge_for_verifier(
            "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        )
        .expect("verifier should be accepted");

        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
