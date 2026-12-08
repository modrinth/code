use std::sync::Arc;

use actix_web::web;

use crate::env::ENV;
use crate::file_hosting::FileHost;
use crate::queue::email::EmailQueue;
use crate::util::anrok;
use crate::util::gotenberg::GotenbergClient;
use crate::{LabrinthConfig, file_hosting};
use crate::{clickhouse, env};

pub mod api_common;
pub mod api_v2;
pub mod api_v3;
pub mod asserts;
pub mod database;
pub mod db;
pub mod dummy_data;
pub mod environment;
pub mod pats;
pub mod permissions;
pub mod scopes;
pub mod search;

// Testing equivalent to 'setup' function, producing a LabrinthConfig
// If making a test, you should probably use environment::TestEnvironment::build() (which calls this)
pub async fn setup(db: &database::TemporaryDatabase) -> LabrinthConfig {
    println!("Setting up labrinth config");
    env::init().expect("failed to initialize environment variables");

    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let pool = db.pool.clone();
    let ro_pool = db.ro_pool.clone();
    let redis_pool = db.redis_pool.clone();
    let search_backend = db.search_backend.clone();
    let file_host: Arc<dyn FileHost> = Arc::new(file_hosting::MockHost::new());
    let file_host = web::Data::<dyn FileHost>::from(file_host);
    clickhouse::create_database(&ENV.CLICKHOUSE_DATABASE)
        .await
        .unwrap();
    clickhouse::run_migrations().await.unwrap();
    let mut clickhouse = clickhouse::init_client().await.unwrap();

    let stripe_client = stripe::Client::new(ENV.STRIPE_API_KEY.clone());

    let anrok_client = anrok::Client::from_env().unwrap();
    let email_queue =
        EmailQueue::init(pool.clone(), redis_pool.clone()).unwrap();
    let gotenberg_client = GotenbergClient::from_env(redis_pool.clone())
        .expect("Failed to create Gotenberg client");
    let kafka_client = actix_web::web::Data::new(
        crate::util::kafka::KafkaClientState::new()
            .await
            .expect("Kafka connection failed"),
    );

    let minecraft_meta_db =
        crate::database::MinecraftMetaDb::connect_url(&db.database_url)
            .await
            .expect("Minecraft metadata database connection failed");
    let minecraft_meta = web::Data::new(
        crate::util::MinecraftMeta::new(minecraft_meta_db)
            .await
            .expect("Minecraft metadata initialization failed"),
    );

    let temporal_client = web::Data::new(
        crate::util::temporal::TemporalClient::from_env()
            .await
            .expect("temporal connection failed"),
    );

    crate::app_setup(
        pool.clone(),
        ro_pool.clone(),
        minecraft_meta,
        redis_pool.clone(),
        search_backend.into(),
        &mut clickhouse,
        file_host.clone(),
        stripe_client,
        anrok_client,
        email_queue,
        gotenberg_client,
        kafka_client,
        temporal_client,
        crate::env::Config::load().expect("failed to load configuration"),
        false,
    )
}

pub fn get_json_val_str(val: impl serde::Serialize) -> String {
    serde_json::to_value(val)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}
