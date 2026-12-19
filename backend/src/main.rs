use std::sync::Arc;

use aco_backend::config::Config;
use aco_backend::routes;
use aco_backend::state::AppState;
use fred::prelude::*;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // SQLx/reqwest/fred enable multiple rustls crypto backends transitively;
    // choose rustls' preferred provider explicitly so Neon/Upstash TLS works.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    }

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    tracing::info!("postgres connected");

    if let Err(error) = aco_backend::auth::ensure_demo_user(&db).await {
        tracing::warn!(%error, "gagal menyiapkan akun demo; jalankan migrasi 0005_auth");
    }

    let redis_cfg = RedisConfig::from_url(&config.redis_url)?;
    let perf_cfg = PerformanceConfig {
        default_command_timeout: std::time::Duration::from_secs(3),
        ..Default::default()
    };
    let conn_cfg = ConnectionConfig {
        connection_timeout: std::time::Duration::from_secs(3),
        internal_command_timeout: std::time::Duration::from_secs(2),
        ..Default::default()
    };
    let reconnect = ReconnectPolicy::new_exponential(0, 500, 15_000, 2);
    let redis = RedisClient::new(redis_cfg, Some(perf_cfg), Some(conn_cfg), Some(reconnect));
    redis.connect();
    let redis =
        match tokio::time::timeout(std::time::Duration::from_secs(3), redis.wait_for_connect())
            .await
        {
            Ok(Ok(())) => {
                tracing::info!("redis connected");
                Some(Arc::new(redis))
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "redis unavailable; HITL/SSE disabled in demo mode");
                None
            }
            Err(_) => {
                tracing::warn!("redis connection timed out; HITL/SSE disabled in demo mode");
                None
            }
        };

    let (event_tx, _) = tokio::sync::broadcast::channel(1024);

    let state = Arc::new(AppState {
        db,
        redis,
        config: Arc::new(config.clone()),
        events: event_tx.clone(),
    });

    aco_backend::worker::spawn_worker(state.clone(), event_tx);
    aco_backend::providers::price::prewarm::spawn_scheduler(state.clone());
    aco_backend::agent::watchdog::spawn(state.clone());

    let app = routes::router(state);

    if config.uses_default_secret() {
        tracing::warn!(
            "APP_SECRET memakai nilai bawaan pengembangan; ganti sebelum dipublikasikan"
        );
    }
    tracing::info!("listening on {}", config.bind_addr);
    let listener = tokio::net::TcpListener::bind(config.bind_addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
