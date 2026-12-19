use std::sync::Arc;

use aco_backend::config::Config;
use aco_backend::providers::price::{bapanas, prewarm};
use aco_backend::state::AppState;
use fred::prelude::*;
use sqlx::postgres::PgPoolOptions;

/// Pre-warm today's regional price matrix.
///
/// One guarded cycle: pull the public Bapanas consumer-price series, fill only
/// the remaining commodity/hub cells with deterministic SYNTHETIC_REF, and
/// mirror the snapshot into Redis under `lock:price-refresh`.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let db = PgPoolOptions::new()
        .max_connections(4)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;

    let redis = match std::env::var("REDIS_URL") {
        Ok(url) => {
            let cfg = RedisConfig::from_url(&url)?;
            let client = RedisClient::new(cfg, None, None, None);
            client.connect();
            match tokio::time::timeout(std::time::Duration::from_secs(3), client.wait_for_connect())
                .await
            {
                Ok(Ok(())) => Some(Arc::new(client)),
                _ => {
                    println!("redis tidak tersedia; lanjut tanpa cache/lock");
                    None
                }
            }
        }
        Err(_) => None,
    };

    let (event_tx, _) = tokio::sync::broadcast::channel(16);
    let state = AppState {
        db,
        redis,
        config: Arc::new(Config::from_env()?),
        events: event_tx,
    };

    let date = bapanas::jakarta_today();
    let report = prewarm::run_guarded(&state, date).await?;
    if report.locked {
        println!("prewarm dilewati: lock harga masih dipegang proses lain");
        return Ok(());
    }
    println!(
        "prewarm {}: {} baris Bapanas, {} sel sintetis, {} sel sudah snapshot, {} harga di-cache",
        report.date, report.rows, report.synthetic_written, report.skipped, report.cached
    );
    Ok(())
}
