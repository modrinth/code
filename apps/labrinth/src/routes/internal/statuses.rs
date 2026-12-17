use crate::auth::AuthenticationError;
use crate::auth::validate::get_user_record_from_bearer_token;
use crate::database::models::friend_item::DBFriend;
use crate::database::models::notification_item::DBNotification;
use crate::database::models::user_item::DBUser;
use crate::database::models::user_preferences_item::DBUserPreferences;
use crate::database::{PgPool, ReadOnlyPgPool};
use crate::models::notifications::{Notification, NotificationBody};
use crate::models::pats::Scopes;
use crate::models::users::User;
use crate::models::v3::preferences::{ActivityPrivacy, UserPreferences};
use crate::queue::session::AuthQueue;
use crate::queue::socket::{
    ActiveSocket, ActiveSockets, SocketId, TunnelSocketType,
};
use crate::routes::ApiError;
use crate::sync::friends::{FRIENDS_CHANNEL_NAME, RedisFriendsMessage};
use crate::sync::status::{
    get_user_status, push_back_user_expiry, replace_user_status,
};
use crate::util::error::Context as _;
use actix_web::web::{Data, Payload};
use actix_web::{HttpRequest, HttpResponse, get, web};
use actix_ws::Message;
use anyhow::Result;
use anyhow::anyhow;
use ariadne::ids::UserId;
use ariadne::networking::message::{
    ClientToServerMessage, ServerToClientMessage,
};
use ariadne::users::UserStatus;
use chrono::Utc;
use either::Either;
use futures_util::future::select;
use futures_util::{StreamExt, TryStreamExt};
use serde::Deserialize;
use std::pin::pin;
use std::sync::atomic::Ordering;
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::{Duration, sleep};
use xredis::RedisPool;

pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    cfg.service(ws_init);
}

#[derive(Deserialize)]
struct LauncherHeartbeatInit {
    code: String,
}

// TODO: Move launcher-specific tunnel traffic to a proper launcher websocket endpoint.
/// Start launcher socket.
#[utoipa::path(
	tag = "statuses",
	responses((status = 101))
)]
#[get("/launcher_socket")]
pub async fn ws_init(
    req: HttpRequest,
    pool: Data<PgPool>,
    ro_pool: Data<ReadOnlyPgPool>,
    web::Query(auth): web::Query<LauncherHeartbeatInit>,
    body: Payload,
    db: Data<ActiveSockets>,
    redis: Data<RedisPool>,
    session_queue: Data<AuthQueue>,
) -> Result<HttpResponse, ApiError> {
    let (scopes, db_user) = get_user_record_from_bearer_token(
        &req,
        Some(&auth.code),
        &**pool,
        &redis,
        &session_queue,
        false,
    )
    .await
    .auth_context("authenticating API request")?
    .auth_context_with(|| AuthenticationError::InvalidCredentials)?;

    if !scopes.contains(Scopes::SESSION_ACCESS) {
        return Err(ApiError::Auth(anyhow!(
            AuthenticationError::InvalidCredentials,
        )));
    }

    let user = User::from_full(db_user);
    let user_id = user.id;

    let (res, mut session, msg_stream) = match actix_ws::handle(&req, body) {
        Ok(x) => x,
        Err(e) => return Ok(e.error_response()),
    };

    let status = UserStatus {
        user_id: user.id,
        profile_name: None,
        last_update: Utc::now(),
    };

    let friends =
        DBFriend::get_user_friends(user.id.into(), Some(true), &***ro_pool)
            .await
            .internal_context("fetching friends from database")?;

    let friend_statuses = if !friends.is_empty() {
        let db = db.clone();
        let redis = redis.clone();
        tokio_stream::iter(friends.iter())
            .map(|x| {
                let db = db.clone();
                let redis = redis.clone();
                async move {
                    get_user_status(
                        if x.user_id == user_id.into() {
                            x.friend_id
                        } else {
                            x.user_id
                        }
                        .into(),
                        &db,
                        &redis,
                    )
                    .await
                }
            })
            .buffer_unordered(16)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .flatten()
            .collect()
    } else {
        Vec::new()
    };

    let _ = session
        .text(
            serde_json::to_string(&ServerToClientMessage::FriendStatuses {
                statuses: friend_statuses,
            })
            .request_context("serializing friend statuses")?,
        )
        .await;

    let unread_launcher_invites =
        DBNotification::get_many_user_exposed_on_site(
            user_id.into(),
            &***ro_pool,
            &redis,
        )
        .await
        .internal_context("fetching notifications from database")?
        .into_iter()
        .filter(|notification| {
            !notification.read
                && matches!(
                    &notification.body,
                    NotificationBody::ServerInvite { .. }
                        | NotificationBody::SharedInstanceInvite { .. }
                        | NotificationBody::SharedInstanceQuarantined { .. }
                )
        })
        .map(Notification::from);

    for notification in unread_launcher_invites {
        let _ = session
            .text(
                serde_json::to_string(&notification)
                    .request_context("serializing launcher notification")?,
            )
            .await;
    }

    let db = db.clone();
    let socket_id = db.next_socket_id.fetch_add(1, Ordering::Relaxed);
    let socket = ActiveSocket::new(status.clone(), session, true);
    let status_lock = socket.status_lock.clone();
    let status_guard = status_lock.lock().await;
    db.sockets.insert(socket_id, socket);
    db.sockets_by_user_id
        .entry(user.id)
        .or_default()
        .insert(socket_id);

    let preferences =
        match DBUserPreferences::get(user.id.into(), &**pool).await {
            Ok(preferences) => preferences,
            Err(err) => {
                drop(status_guard);
                close_socket(socket_id, &pool, &ro_pool, &db, &redis)
                    .await
                    .ok();
                return Err(err).internal_context("fetching user preferences");
            }
        };
    let activity_hidden = UserPreferences::resolve(preferences)
        .social
        .activity_privacy
        == ActivityPrivacy::None;
    if let Some(mut socket) = db.sockets.get_mut(&socket_id) {
        socket.activity_hidden = activity_hidden;
    }

    #[cfg(debug_assertions)]
    tracing::info!("Connection {socket_id} opened by {}", user.id);

    if let Err(err) = DBUser::update_last_seen(user.id.into(), &**pool).await {
        tracing::warn!("failed to update last seen time: {err:#}");
    }
    if !activity_hidden {
        replace_user_status(None, Some(&status), &redis)
            .await
            .internal_context("reading HTTP response body")?;
        broadcast_friends_message(
            &redis,
            RedisFriendsMessage::StatusUpdate { status },
        )
        .await
        .internal_context("reading HTTP response body")?;
    }
    drop(status_guard);

    let (shutdown_sender, mut shutdown_receiver) =
        tokio::sync::oneshot::channel::<()>();

    {
        let db = db.clone();
        let redis = redis.clone();
        actix_web::rt::spawn(async move {
            while shutdown_receiver.try_recv() == Err(TryRecvError::Empty) {
                sleep(Duration::from_secs(30)).await;
                let Some((mut session, activity_hidden)) =
                    db.sockets.get(&socket_id).map(|socket| {
                        (socket.socket.clone(), socket.activity_hidden)
                    })
                else {
                    continue;
                };
                let _ = session.ping(&[]).await;
                if !activity_hidden {
                    let _ = push_back_user_expiry(user_id, &redis).await;
                }
            }
        });
    }

    let mut stream = msg_stream.into_stream();

    actix_web::rt::spawn(async move {
        loop {
            let next = pin!(stream.next());
            let timeout = pin!(sleep(Duration::from_secs(30)));
            let futures_util::future::Either::Left((Some(msg), _)) =
                select(next, timeout).await
            else {
                break;
            };

            let message = match msg {
                Ok(Message::Text(text)) => {
                    ClientToServerMessage::deserialize(Either::Left(&text))
                }

                Ok(Message::Binary(bytes)) => {
                    ClientToServerMessage::deserialize(Either::Right(&bytes))
                }

                Ok(Message::Close(_)) => break,

                Ok(Message::Ping(msg)) => {
                    if let Some(socket) = db.sockets.get(&socket_id) {
                        let _ = socket.socket.clone().pong(&msg).await;
                    }
                    continue;
                }

                _ => continue,
            };

            if message.is_err() {
                continue;
            }
            let message = message.unwrap();

            #[cfg(debug_assertions)]
            if !message.is_binary() {
                tracing::info!(
                    "Received message from {socket_id}: {message:?}"
                );
            }

            match message {
                ClientToServerMessage::StatusUpdate { profile_name } => {
                    let Some(status_lock) = db
                        .sockets
                        .get(&socket_id)
                        .map(|socket| socket.status_lock.clone())
                    else {
                        continue;
                    };
                    let _status_guard = status_lock.lock().await;
                    if let Some(mut pair) = db.sockets.get_mut(&socket_id) {
                        let ActiveSocket {
                            status,
                            activity_hidden,
                            ..
                        } = pair.value_mut();
                        let activity_hidden = *activity_hidden;

                        let old_status = status.clone();

                        if status
                            .profile_name
                            .as_ref()
                            .is_some_and(|x| x.len() > 64)
                        {
                            return;
                        }

                        status.profile_name = profile_name;
                        status.last_update = Utc::now();

                        let user_status = status.clone();
                        // We drop the pair to avoid holding the lock for too long
                        drop(pair);

                        if activity_hidden {
                            continue;
                        }

                        let _ = replace_user_status(
                            Some(&old_status),
                            Some(&user_status),
                            &redis,
                        )
                        .await;
                        let _ = broadcast_friends_message(
                            &redis,
                            RedisFriendsMessage::StatusUpdate {
                                status: user_status,
                            },
                        )
                        .await;
                    }
                }

                ClientToServerMessage::SocketListen { .. } => {
                    // TODO: Listen to socket
                    // The code below probably won't need changes, but there's no way to connect to
                    // a tunnel socket yet, so we shouldn't be storing them

                    // let Some(active_socket) = db.sockets.get(&socket_id) else {
                    //     return;
                    // };
                    // let Vacant(entry) = db.tunnel_sockets.entry(socket) else {
                    //     continue;
                    // };
                    // entry.insert(TunnelSocket::new(
                    //     socket_id,
                    //     TunnelSocketType::Listening,
                    // ));
                    // active_socket.owned_tunnel_sockets.insert(socket);
                    // let _ = broadcast_friends(
                    //     user.id,
                    //     ServerToClientMessage::FriendSocketListening {
                    //         user: user.id,
                    //         socket,
                    //     },
                    //     &pool,
                    //     &db,
                    //     None,
                    // )
                    // .await;
                }
                ClientToServerMessage::SocketClose { socket } => {
                    let Some(active_socket) = db.sockets.get(&socket_id) else {
                        return;
                    };
                    if active_socket
                        .owned_tunnel_sockets
                        .remove(&socket)
                        .is_none()
                    {
                        continue;
                    }
                    let Some((_, tunnel_socket)) =
                        db.tunnel_sockets.remove(&socket)
                    else {
                        continue;
                    };
                    match tunnel_socket.socket_type {
                        TunnelSocketType::Listening => {
                            let _ = broadcast_to_local_friends(
                                user.id,
                                ServerToClientMessage::FriendSocketStoppedListening { user: user.id },
                                &ro_pool,
                                &db,
                            )
                            .await;
                        }
                        TunnelSocketType::Connected { connected_to } => {
                            let Some((_, other)) =
                                db.tunnel_sockets.remove(&connected_to)
                            else {
                                continue;
                            };
                            let Some(other_user) = db.sockets.get(&other.owner)
                            else {
                                continue;
                            };
                            let _ = send_message(
                                &other_user,
                                &ServerToClientMessage::SocketClosed { socket },
                            )
                            .await;
                        }
                    }
                }
                ClientToServerMessage::SocketSend { socket, data } => {
                    let Some(tunnel_socket) = db.tunnel_sockets.get(&socket)
                    else {
                        continue;
                    };
                    if tunnel_socket.owner != socket_id {
                        continue;
                    }
                    let TunnelSocketType::Connected { connected_to } =
                        tunnel_socket.socket_type
                    else {
                        continue;
                    };
                    let Some(other_tunnel) =
                        db.tunnel_sockets.get(&connected_to)
                    else {
                        continue;
                    };
                    let Some(other_user) = db.sockets.get(&other_tunnel.owner)
                    else {
                        continue;
                    };
                    let _ = send_message(
                        &other_user,
                        &ServerToClientMessage::SocketData {
                            socket: connected_to,
                            data,
                        },
                    )
                    .await;
                }
            }
        }

        let _ = shutdown_sender.send(());
        let _ = close_socket(socket_id, &pool, &ro_pool, &db, &redis).await;
    });

    Ok(res)
}

pub async fn broadcast_friends_message(
    redis: &RedisPool,
    message: RedisFriendsMessage,
) -> Result<()> {
    redis
        .publish(FRIENDS_CHANNEL_NAME, message)
        .await
        .context("publishing friends message to redis")?;

    Ok(())
}

pub async fn broadcast_to_local_friends(
    user_id: UserId,
    message: ServerToClientMessage,
    ro_pool: &ReadOnlyPgPool,
    sockets: &ActiveSockets,
) -> Result<()> {
    let friends =
        DBFriend::get_user_friends(user_id.into(), Some(true), &**ro_pool)
            .await
            .context("fetching user friends from database")?;

    broadcast_to_known_local_friends(user_id, message, sockets, friends)
        .await
        .context("broadcasting message to local friends")
}

async fn broadcast_to_known_local_friends(
    user_id: UserId,
    message: ServerToClientMessage,
    sockets: &ActiveSockets,
    friends: Vec<DBFriend>,
) -> Result<()> {
    for friend in friends {
        let friend_id = if friend.user_id == user_id.into() {
            friend.friend_id
        } else {
            friend.user_id
        };

        if friend.accepted
            && let Some(socket_ids) =
                sockets.sockets_by_user_id.get(&friend_id.into())
        {
            for socket_id in socket_ids.iter() {
                if let Some(socket) = sockets.sockets.get(&socket_id) {
                    let _ = send_message(socket.value(), &message).await;
                }
            }
        }
    }

    Ok(())
}

pub async fn send_message(
    socket: &ActiveSocket,
    message: &ServerToClientMessage,
) -> Result<()> {
    let mut socket = socket.socket.clone();

    // FIXME Probably shouldn't swallow sending errors
    let _ = match message.serialize() {
        Ok(Either::Left(text)) => socket.text(text).await,
        Ok(Either::Right(bytes)) => socket.binary(bytes).await,
        Err(_) => Ok(()), // TODO: Maybe should log these? Though it is the backend
    };

    Ok(())
}

pub async fn send_message_to_user(
    db: &ActiveSockets,
    user: UserId,
    message: &ServerToClientMessage,
) -> Result<()> {
    if let Some(socket_ids) = db.sockets_by_user_id.get(&user) {
        for socket_id in socket_ids.iter() {
            if let Some(socket) = db.sockets.get(&socket_id) {
                send_message(&socket, message)
                    .await
                    .context("sending websocket message to user")?;
            }
        }
    }

    Ok(())
}

pub async fn send_notification_to_user(
    db: &ActiveSockets,
    user: UserId,
    notification: &Notification,
) -> Result<()> {
    let message = serde_json::to_string(notification)
        .context("serializing websocket notification")?;

    if let Some(socket_ids) = db.sockets_by_user_id.get(&user) {
        for socket_id in socket_ids.iter() {
            if let Some(socket) = db.sockets.get(&socket_id) {
                let mut socket = socket.socket.clone();
                let _ = socket.text(message.clone()).await;
            }
        }
    }

    Ok(())
}

pub async fn apply_activity_privacy(
    user_id: UserId,
    hidden: bool,
    sockets: &ActiveSockets,
    redis: &RedisPool,
) -> Result<()> {
    let Some(socket_ids) = sockets
        .sockets_by_user_id
        .get(&user_id)
        .map(|ids| ids.iter().map(|id| *id).collect::<Vec<_>>())
    else {
        return Ok(());
    };

    let mut any_changed = false;
    for socket_id in socket_ids {
        let Some(status_lock) = sockets
            .sockets
            .get(&socket_id)
            .map(|socket| socket.status_lock.clone())
        else {
            continue;
        };
        let _status_guard = status_lock.lock().await;

        let Some(status) =
            sockets.sockets.get_mut(&socket_id).and_then(|mut socket| {
                (socket.activity_hidden != hidden).then(|| {
                    socket.activity_hidden = hidden;
                    socket.status.clone()
                })
            })
        else {
            continue;
        };
        any_changed = true;

        if hidden {
            replace_user_status(Some(&status), None, redis)
                .await
                .context("removing user status from redis")?;
        } else {
            replace_user_status(None, Some(&status), redis)
                .await
                .context("adding user status to redis")?;
            broadcast_friends_message(
                redis,
                RedisFriendsMessage::StatusUpdate { status },
            )
            .await
            .context("broadcasting user status")?;
        }
    }

    if hidden && any_changed {
        broadcast_friends_message(
            redis,
            RedisFriendsMessage::UserOffline { user: user_id },
        )
        .await
        .context("broadcasting user offline status")?;
    }

    Ok(())
}

pub async fn close_socket(
    id: SocketId,
    pool: &PgPool,
    ro_pool: &ReadOnlyPgPool,
    db: &ActiveSockets,
    redis: &RedisPool,
) -> Result<()> {
    if let Some((_, socket)) = db.sockets.remove(&id) {
        let user_id = socket.status.user_id;
        db.sockets_by_user_id.remove_if(&user_id, |_, sockets| {
            sockets.remove(&id);
            sockets.is_empty()
        });

        let _ = socket.socket.close(None).await;

        if let Err(err) = DBUser::update_last_seen(user_id.into(), pool).await {
            tracing::warn!("failed to update last seen time: {err:#}");
        }
        if !socket.activity_hidden {
            replace_user_status(Some(&socket.status), None, redis)
                .await
                .context("removing user status from redis")?;
            broadcast_friends_message(
                redis,
                RedisFriendsMessage::UserOffline { user: user_id },
            )
            .await
            .context("broadcasting user offline status")?;
        }

        for owned_socket in socket.owned_tunnel_sockets {
            let Some((_, tunnel_socket)) =
                db.tunnel_sockets.remove(&owned_socket)
            else {
                continue;
            };
            match tunnel_socket.socket_type {
                TunnelSocketType::Listening => {
                    let _ = broadcast_to_local_friends(
                        user_id,
                        ServerToClientMessage::SocketClosed {
                            socket: owned_socket,
                        },
                        ro_pool,
                        db,
                    )
                    .await;
                }
                TunnelSocketType::Connected { connected_to } => {
                    let Some((_, other)) =
                        db.tunnel_sockets.remove(&connected_to)
                    else {
                        continue;
                    };
                    let Some(other_user) = db.sockets.get(&other.owner) else {
                        continue;
                    };
                    let _ = send_message(
                        &other_user,
                        &ServerToClientMessage::SocketClosed {
                            socket: connected_to,
                        },
                    )
                    .await;
                }
            }
        }
    }

    Ok(())
}
