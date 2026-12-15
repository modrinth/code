use crate::auth::get_user_from_headers;
use crate::database::models::blocked_user_item::DBBlockedUser;
use crate::database::models::friend_item::DBFriend;
use crate::database::models::{DBUser, DBUserId};
use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models::pats::Scopes;
use crate::models::users::UserFriend;
use crate::queue::session::AuthQueue;
use crate::queue::socket::ActiveSockets;
use crate::routes::ApiError;
use crate::routes::internal::statuses::{
    broadcast_friends_message, send_message_to_user,
};
use crate::sync::friends::RedisFriendsMessage;
use crate::sync::status::get_user_status;
use crate::util::error::ApiContext as _;
use crate::util::error::Context as _;
use actix_web::{HttpRequest, HttpResponse, delete, get, post, web};
use anyhow::anyhow;
use ariadne::networking::message::ServerToClientMessage;
use chrono::Utc;
use xredis::RedisPool;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(add_friend);
    cfg.service(remove_friend);
    cfg.service(friends);
}

/// Add a friend.  
#[utoipa::path(tag = "friends", responses((status = NO_CONTENT)))]
#[post("/friend/{id}")]
pub async fn add_friend(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    db: web::Data<ActiveSockets>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let string = info.into_inner().0;
    let Some(friend) = DBUser::get(&string, &**pool, &redis)
        .await
        .internal_context("fetching user from database")?
    else {
        return Err(ApiError::NotFound(anyhow!("resource not found")));
    };

    if DBBlockedUser::is_blocked(friend.id, user.id.into(), &**pool)
        .await
        .internal_context("checking whether target user blocked requester")?
    {
        return Err(ApiError::Request(anyhow!(
            "You've been blocked the other user!",
        )));
    } else if DBBlockedUser::is_blocked(user.id.into(), friend.id, &**pool)
        .await
        .internal_context("checking whether requester blocked target user")?
    {
        return Err(ApiError::Request(anyhow!(
            "You've blocked the other user!",
        )));
    }

    let mut transaction = pool
        .begin()
        .await
        .internal_context("starting database transaction")?;

    if let Some(friend) =
        DBFriend::get_friend(user.id.into(), friend.id, &**pool)
            .await
            .internal_context("fetching friend from database")?
    {
        if friend.accepted {
            return Err(ApiError::Request(anyhow!(
                "You are already friends with this user!",
            )));
        }

        if !friend.accepted && user.id != friend.friend_id.into() {
            return Err(ApiError::Request(anyhow!(
                "You cannot accept your own friend request!",
            )));
        }

        DBFriend::update_friend(
            friend.user_id,
            friend.friend_id,
            true,
            &mut transaction,
        )
        .await
        .internal_context("updating friend in database")?;

        async fn send_friend_status(
            user_id: DBUserId,
            friend_id: DBUserId,
            sockets: &ActiveSockets,
            redis: &RedisPool,
        ) -> Result<(), ApiError> {
            if let Some(friend_status) =
                get_user_status(user_id.into(), sockets, redis).await
            {
                broadcast_friends_message(
                    redis,
                    RedisFriendsMessage::DirectStatusUpdate {
                        to_user: friend_id.into(),
                        status: friend_status,
                    },
                )
                .await
                .internal_context("updating friend in database")?;
            }

            Ok(())
        }

        send_friend_status(friend.user_id, friend.friend_id, &db, &redis)
            .await
            .api_context("executing `send_friend_status`")?;
        send_friend_status(friend.friend_id, friend.user_id, &db, &redis)
            .await
            .api_context("executing `send_friend_status`")?;
    } else {
        if friend.id == user.id.into() {
            return Err(ApiError::Request(anyhow!(
                "You cannot add yourself as a friend!",
            )));
        }

        if !friend.allow_friend_requests {
            return Err(ApiError::Request(anyhow!(
                "Friend requests are disabled for this user!",
            )));
        }

        DBFriend {
            user_id: user.id.into(),
            friend_id: friend.id,
            created: Utc::now(),
            accepted: false,
        }
        .insert(&mut transaction)
        .await
        .internal_context(
            "inserting database records for `send_friend_status`",
        )?;

        send_message_to_user(
            &db,
            friend.id.into(),
            &ServerToClientMessage::FriendRequest { from: user.id },
        )
        .await
        .internal_context(
            "inserting database records for `send_friend_status`",
        )?;
    }

    transaction
        .commit()
        .await
        .internal_context("committing database transaction")?;

    Ok(HttpResponse::NoContent().body(""))
}

/// Remove a friend.  
#[utoipa::path(tag = "friends", responses((status = NO_CONTENT)))]
#[delete("/friend/{id}")]
pub async fn remove_friend(
    req: HttpRequest,
    info: web::Path<(String,)>,
    pool: web::Data<PgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
    db: web::Data<ActiveSockets>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &**pool,
        &redis,
        &session_queue,
        Scopes::USER_WRITE,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let string = info.into_inner().0;
    let friend = DBUser::get(&string, &**pool, &redis)
        .await
        .internal_context("fetching user from database")?;

    if let Some(friend) = friend {
        let mut transaction = pool
            .begin()
            .await
            .internal_context("starting database transaction")?;

        DBFriend::remove(user.id.into(), friend.id, &mut transaction)
            .await
            .internal_context("deleting friend from database")?;

        send_message_to_user(
            &db,
            friend.id.into(),
            &ServerToClientMessage::FriendRequestRejected { from: user.id },
        )
        .await
        .internal_context("deleting friend from database")?;

        transaction
            .commit()
            .await
            .internal_context("committing database transaction")?;

        Ok(HttpResponse::NoContent().body(""))
    } else {
        Err(ApiError::NotFound(anyhow!("resource not found")))
    }
}

/// List friends.  
#[utoipa::path(tag = "friends", responses((status = OK, body = Vec<UserFriend>)))]
#[get("/friends")]
pub async fn friends(
    req: HttpRequest,
    pool: web::Data<ReadOnlyPgPool>,
    redis: web::Data<RedisPool>,
    session_queue: web::Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let user = get_user_from_headers(
        &req,
        &***pool,
        &redis,
        &session_queue,
        Scopes::USER_READ,
    )
    .await
    .auth_context("authenticating API request")?
    .user;

    let user_id: DBUserId = user.id.into();
    let last_seen = DBFriend::get_user_friends_last_seen(user_id, &***pool)
        .await
        .internal_context("fetching friends last seen times from database")?;

    let friends = DBFriend::get_user_friends(user_id, None, &***pool)
        .await
        .internal_context("fetching friends from database")?
        .into_iter()
        .map(|friend| {
            let other_id = if friend.user_id == user_id {
                friend.friend_id
            } else {
                friend.user_id
            };
            let last_seen = friend
                .accepted
                .then(|| last_seen.get(&other_id).copied())
                .flatten();
            UserFriend::from(friend, last_seen)
        })
        .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(friends))
}
