#![recursion_limit = "256"]

use std::fmt::{Debug, Display};
use std::future::Future;
use std::hash::Hash;
use std::sync::Arc;

use anyhow::{Context, Result};
use dashmap::DashMap;
use prometheus::Registry;
use redis::aio::ConnectionLike;
use redis::{FromRedisValue, ToRedisArgs};
use serde::Serialize;
use serde::de::DeserializeOwned;

mod blocking;
mod cache;
mod commands;
mod config;
mod connection;
mod key;
mod metrics;
mod pubsub;
mod routing;
mod util;

use cache::{CacheManager, ConnectionProvider};
pub use cache::{
    CacheSettings, Codec, EncodingFormat, InvalidCodec, InvalidEncodingFormat,
    RedisValue,
};
pub use config::{
    CacheLockingStrategy, InvalidCacheLockingStrategy,
    InvalidRedisConnectionType, InvalidRedisMode,
    InvalidRedisReadReplicaStrategy, ReadReplicaStrategy, RedisConfig,
    RedisConfigError, RedisConnectionType, RedisTopology,
};
use connection::RedisBackend;
pub use key::KeyBuilder;

#[derive(Clone)]
pub struct RedisPool {
    backend: RedisBackend,
    blocking: blocking::RedisBlockingPool,
    cache: CacheManager,
    config: RedisConfig,
    key_builder: KeyBuilder,
}

pub struct RedisConnection {
    inner: connection::RedisConnection,
    key_builder: KeyBuilder,
    settings: CacheSettings,
}

impl RedisPool {
    pub async fn new(
        meta_namespace: impl Into<Arc<str>>,
        config: RedisConfig,
        cache_settings: CacheSettings,
    ) -> Result<Self> {
        tracing::info!(
            strategy = %config.cache_locking_strategy(),
            "configured Redis cache locking"
        );

        let backend = RedisBackend::new(&config)
            .await
            .context("creating Redis command backend")?;

        let blocking = blocking::RedisBlockingPool::new(&config)
            .await
            .context("creating Redis blocking pool")?;
        let key_builder = KeyBuilder::new(meta_namespace, config.topology());
        let cache = CacheManager::new(key_builder.clone(), cache_settings);

        Ok(Self {
            backend,
            blocking,
            cache,
            config,
            key_builder,
        })
    }

    pub fn key(&self) -> &KeyBuilder {
        &self.key_builder
    }
}

impl RedisPool {
    pub async fn connect(&self) -> Result<RedisConnection> {
        Ok(RedisConnection {
            inner: self
                .backend
                .connect()
                .await
                .context("connecting to Redis")?,
            key_builder: self.key_builder.clone(),
            settings: self.cache.settings().clone(),
        })
    }

    pub async fn register_and_set_metrics(
        &self,
        registry: &Registry,
    ) -> Result<()> {
        self.backend
            .register_metrics(registry)
            .context("registering Redis command pool metrics")?;
        self.blocking
            .register_metrics(registry)
            .context("registering Redis blocking pool metrics")
    }

    pub async fn get_keys_with_cache<F, Fut, T, K, E>(
        &self,
        namespace: &str,
        use_cache: bool,
        keys: &[K],
        closure: F,
    ) -> Result<Vec<T>>
    where
        F: FnOnce(Vec<K>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, T>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize
            + Debug,
    {
        if use_cache {
            self.get_cached_keys(namespace, keys, closure).await
        } else {
            Ok(closure(keys.to_vec())
                .await
                .map_err(Into::<anyhow::Error>::into)
                .context("fetching uncached values")?
                .into_iter()
                .map(|(_, value)| value)
                .collect())
        }
    }

    pub async fn get_cached_keys<F, Fut, T, K, E>(
        &self,
        namespace: &str,
        keys: &[K],
        closure: F,
    ) -> Result<Vec<T>>
    where
        F: FnOnce(Vec<K>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, T>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize
            + Debug,
    {
        self.cache
            .get_cached_keys(self, namespace, keys, closure)
            .await
    }

    pub async fn get_cached_keys_raw<F, Fut, T, K, E>(
        &self,
        namespace: &str,
        keys: &[K],
        closure: F,
    ) -> Result<std::collections::HashMap<K, T>>
    where
        F: FnOnce(Vec<K>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, T>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize
            + Debug,
    {
        self.cache
            .get_cached_keys_raw(self, namespace, keys, closure)
            .await
    }

    pub async fn get_keys_with_slug_cache<F, Fut, T, I, K, S, E>(
        &self,
        namespace: &str,
        slug_namespace: &str,
        case_sensitive: bool,
        use_cache: bool,
        keys: &[I],
        closure: F,
    ) -> Result<Vec<T>>
    where
        F: FnOnce(Vec<I>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, (Option<S>, T)>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        I: Display + Hash + Eq + PartialEq + Clone + Debug,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize,
        S: Display + Clone + DeserializeOwned + Serialize + Debug,
    {
        if use_cache {
            self.get_cached_keys_with_slug(
                namespace,
                slug_namespace,
                case_sensitive,
                keys,
                closure,
            )
            .await
        } else {
            Ok(closure(keys.to_vec())
                .await
                .map_err(Into::<anyhow::Error>::into)
                .context("fetching uncached values by slug")?
                .into_iter()
                .map(|(_, (_, value))| value)
                .collect())
        }
    }

    pub async fn get_cached_keys_with_slug<F, Fut, T, I, K, S, E>(
        &self,
        namespace: &str,
        slug_namespace: &str,
        case_sensitive: bool,
        keys: &[I],
        closure: F,
    ) -> Result<Vec<T>>
    where
        F: FnOnce(Vec<I>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, (Option<S>, T)>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        I: Display + Hash + Eq + PartialEq + Clone + Debug,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize,
        S: Display + Clone + DeserializeOwned + Serialize + Debug,
    {
        self.cache
            .get_cached_keys_with_slug(
                self,
                namespace,
                slug_namespace,
                case_sensitive,
                keys,
                closure,
            )
            .await
    }

    pub async fn get_cached_keys_raw_with_slug<F, Fut, T, I, K, S, E>(
        &self,
        namespace: &str,
        slug_namespace: Option<&str>,
        case_sensitive: bool,
        keys: &[I],
        closure: F,
    ) -> Result<std::collections::HashMap<K, T>>
    where
        F: FnOnce(Vec<I>) -> Fut,
        Fut: Future<Output = Result<DashMap<K, (Option<S>, T)>, E>>,
        E: Into<anyhow::Error>,
        T: Serialize + DeserializeOwned,
        I: Display + Hash + Eq + PartialEq + Clone + Debug,
        K: Display
            + Hash
            + Eq
            + PartialEq
            + Clone
            + DeserializeOwned
            + Serialize,
        S: Display + Clone + DeserializeOwned + Serialize + Debug,
    {
        self.cache
            .get_cached_keys_raw_with_slug(
                self,
                namespace,
                slug_namespace,
                case_sensitive,
                keys,
                closure,
            )
            .await
    }
}

impl ConnectionProvider for RedisPool {
    type Connection = RedisConnection;

    fn connect(&self) -> impl Future<Output = Result<Self::Connection>> + Send {
        RedisPool::connect(self)
    }
}

impl RedisConnection {
    pub fn key(&self) -> &KeyBuilder {
        &self.key_builder
    }

    pub async fn set<D>(
        &mut self,
        key: &str,
        data: D,
        expiry: Option<i64>,
    ) -> Result<()>
    where
        D: ToRedisArgs + Send + Sync + Debug,
    {
        commands::set(
            &mut self.inner,
            key,
            data,
            expiry.unwrap_or(self.settings.default_expiry),
        )
        .await
    }

    pub async fn set_serialized<D>(
        &mut self,
        key: &str,
        data: D,
        expiry: Option<i64>,
    ) -> Result<()>
    where
        D: Serialize,
    {
        commands::set_serialized(
            &mut self.inner,
            key,
            data,
            expiry,
            &self.settings,
        )
        .await
    }

    pub async fn get(&mut self, key: &str) -> Result<Option<String>> {
        commands::get(&mut self.inner, key).await
    }

    pub async fn get_many(
        &mut self,
        keys: &[String],
    ) -> Result<Vec<Option<Vec<u8>>>> {
        commands::get_many(&mut self.inner, keys).await
    }

    pub async fn get_many_typed<R>(
        &mut self,
        keys: &[String],
    ) -> Result<Vec<Option<R>>>
    where
        R: FromRedisValue,
    {
        commands::get_many_as(&mut self.inner, keys).await
    }

    pub async fn get_deserialized<R>(&mut self, key: &str) -> Result<Option<R>>
    where
        R: for<'a> serde::Deserialize<'a>,
    {
        commands::get_deserialized(&mut self.inner, key, &self.settings).await
    }

    /// Atomically gets and deletes the value, so only one caller can ever receive it.
    pub async fn take_deserialized<R>(&mut self, key: &str) -> Result<Option<R>>
    where
        R: for<'a> serde::Deserialize<'a>,
    {
        commands::take_deserialized(&mut self.inner, key, &self.settings).await
    }

    pub async fn get_many_deserialized<R>(
        &mut self,
        keys: &[String],
    ) -> Result<Vec<Option<R>>>
    where
        R: for<'a> serde::Deserialize<'a>,
    {
        commands::get_many_deserialized(&mut self.inner, keys, &self.settings)
            .await
    }

    pub async fn delete(&mut self, key: &str) -> Result<()> {
        commands::delete(&mut self.inner, key).await
    }

    pub async fn delete_many(&mut self, keys: &[String]) -> Result<()> {
        commands::delete_many(&mut self.inner, keys).await
    }

    pub async fn lpush<D>(&mut self, key: &str, value: D) -> Result<()>
    where
        D: ToRedisArgs + Send + Sync + Debug,
    {
        commands::lpush(&mut self.inner, key, value).await
    }

    pub async fn incr(&mut self, key: &str) -> Result<Option<u64>> {
        commands::incr(&mut self.inner, key).await
    }
}

impl ConnectionLike for RedisConnection {
    fn req_packed_command<'a>(
        &'a mut self,
        command: &'a redis::Cmd,
    ) -> redis::RedisFuture<'a, redis::Value> {
        self.inner.req_packed_command(command)
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        pipeline: &'a redis::Pipeline,
        offset: usize,
        count: usize,
    ) -> redis::RedisFuture<'a, Vec<redis::Value>> {
        self.inner.req_packed_commands(pipeline, offset, count)
    }

    fn get_db(&self) -> i64 {
        self.inner.get_db()
    }
}

impl connection::RoutableConnection for RedisConnection {
    fn route_command<'a>(
        &'a mut self,
        command: redis::Cmd,
        routing: redis::cluster_routing::RoutingInfo,
    ) -> redis::RedisFuture<'a, redis::Value> {
        self.inner.route_command(command, routing)
    }
}
