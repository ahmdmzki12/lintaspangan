use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeZone, Utc};
use fred::types::Expiration;
use rust_decimal::Decimal;
use sqlx::PgPool;

use crate::providers::price::{bapanas, synthetic};
use crate::state::AppState;

pub const PRICE_REFRESH_LOCK: &str = "lock:price-refresh";
pub const PRICE_SNAP_TTL_SECONDS: i64 = 36 * 3600;

/// Fill only cells that have no public quote yet with the deterministic
/// synthetic reference. Returns `(written, skipped)`.
pub async fn fill_synthetic(db: &PgPool, date: NaiveDate) -> anyhow::Result<(usize, usize)> {
    let covered: HashSet<(i16, i16)> = sqlx::query_as(
        r#"SELECT commodity_id, hub_id
           FROM regional_market_prices
           WHERE price_date = $1 AND source = 'SNAPSHOT'"#,
    )
    .bind(date)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();

    let commodities: Vec<(i16, Decimal)> =
        sqlx::query_as("SELECT id, reference_price_per_kg FROM commodities")
            .fetch_all(db)
            .await?;
    let hubs: Vec<(i16, String)> = sqlx::query_as("SELECT id, code FROM hubs WHERE is_market")
        .fetch_all(db)
        .await?;

    let mut written = 0usize;
    let mut skipped = 0usize;
    for (cid, reference) in &commodities {
        for (hid, code) in &hubs {
            if covered.contains(&(*cid, *hid)) {
                skipped += 1;
                continue;
            }
            let price = synthetic::synthetic_price(*reference, *cid, code);
            sqlx::query(
                r#"INSERT INTO regional_market_prices (commodity_id, hub_id, price_date, price_per_kg, source)
                   VALUES ($1,$2,$3,$4,'SYNTHETIC_REF')
                   ON CONFLICT (commodity_id, hub_id, price_date, source) DO NOTHING"#,
            )
            .bind(cid)
            .bind(hid)
            .bind(date)
            .bind(price)
            .execute(db)
            .await?;
            written += 1;
        }
    }
    Ok((written, skipped))
}

/// Mirror today's resolved matrix into Redis keys used by T1 as a fast cache.
pub async fn write_price_cache(
    redis: &fred::clients::RedisClient,
    db: &PgPool,
    date: NaiveDate,
) -> anyhow::Result<usize> {
    use fred::interfaces::KeysInterface;

    let rows: Vec<(i16, String, Decimal)> = sqlx::query_as(
        r#"SELECT p.commodity_id, h.code, p.price_per_kg
           FROM regional_market_prices p
           JOIN hubs h ON h.id = p.hub_id
           WHERE p.price_date = $1
             AND p.source = 'SNAPSHOT'"#,
    )
    .bind(date)
    .fetch_all(db)
    .await?;

    for (cid, hub, price) in &rows {
        let key = format!("price:snap:{cid}:{hub}");
        let _: Option<String> = redis
            .set(
                key,
                price.to_string(),
                Some(Expiration::EX(PRICE_SNAP_TTL_SECONDS)),
                None,
                false,
            )
            .await?;
    }
    Ok(rows.len())
}

pub(crate) async fn acquire_lock(redis: &fred::clients::RedisClient, owner: &str) -> bool {
    use fred::interfaces::KeysInterface;
    use fred::types::SetOptions;

    let acquired: Option<String> = redis
        .set(
            PRICE_REFRESH_LOCK,
            owner,
            Some(Expiration::PX(120_000)),
            Some(SetOptions::NX),
            false,
        )
        .await
        .unwrap_or(None);
    acquired.is_some()
}

pub(crate) async fn release_lock(redis: &fred::clients::RedisClient, owner: &str) {
    use fred::interfaces::KeysInterface;

    let current: Option<String> = redis.get(PRICE_REFRESH_LOCK).await.unwrap_or(None);
    if current.as_deref() == Some(owner) {
        let _: i64 = redis.del(PRICE_REFRESH_LOCK).await.unwrap_or(0);
    }
}

#[derive(Debug, serde::Serialize)]
pub struct PrewarmReport {
    pub date: NaiveDate,
    pub status: &'static str,
    pub rows: usize,
    pub synthetic_written: usize,
    pub skipped: usize,
    pub cached: usize,
    pub locked: bool,
}

/// One guarded pre-warm cycle: acquire `lock:price-refresh`, pull Bapanas,
/// fill the synthetic gaps, and mirror the result into Redis.
pub async fn run_guarded(state: &AppState, date: NaiveDate) -> anyhow::Result<PrewarmReport> {
    if crate::routes::demo::is_offline(state).await {
        return Ok(PrewarmReport {
            date,
            status: "offline_cache",
            rows: 0,
            synthetic_written: 0,
            skipped: 0,
            cached: 0,
            locked: false,
        });
    }
    let owner = uuid::Uuid::new_v4().to_string();
    let mut locked = false;
    if let Some(redis) = state.redis.as_deref() {
        if !acquire_lock(redis, &owner).await {
            return Ok(PrewarmReport {
                date,
                status: "locked",
                rows: 0,
                synthetic_written: 0,
                skipped: 0,
                cached: 0,
                locked: true,
            });
        }
        locked = true;
    }

    let refresh = bapanas::refresh_snapshots(&state.db, date)
        .await
        .map_err(|err| anyhow::anyhow!("Bapanas: {err}"))?;
    let (synthetic_written, skipped) = fill_synthetic(&state.db, date).await?;
    let cached = match state.redis.as_deref() {
        Some(redis) => write_price_cache(redis, &state.db, date).await.unwrap_or(0),
        None => 0,
    };

    if locked {
        if let Some(redis) = state.redis.as_deref() {
            release_lock(redis, &owner).await;
        }
    }

    Ok(PrewarmReport {
        date,
        status: refresh.status,
        rows: refresh.rows,
        synthetic_written,
        skipped,
        cached,
        locked: false,
    })
}

/// 05:30 WIB in UTC, used by the daily scheduler.
pub fn next_run_utc(now: DateTime<Utc>) -> DateTime<Utc> {
    let wib = FixedOffset::east_opt(7 * 3600).expect("WIB offset");
    let local = now.with_timezone(&wib);
    let mut target = wib
        .with_ymd_and_hms(local.year(), local.month(), local.day(), 5, 30, 0)
        .single()
        .expect("valid WIB wall clock");
    if target <= local {
        let next_day = target.date_naive() + chrono::Duration::days(1);
        target = wib
            .with_ymd_and_hms(next_day.year(), next_day.month(), next_day.day(), 5, 30, 0)
            .single()
            .expect("valid WIB wall clock");
    }
    target.with_timezone(&Utc)
}

/// Daily 05:30 WIB pre-warm. No-op work is skipped when the DB is busy.
pub fn spawn_scheduler(state: Arc<AppState>) {
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let next = next_run_utc(now);
            let wait = (next - now).to_std().unwrap_or(Duration::from_secs(3600));
            tokio::time::sleep(wait).await;
            let date = bapanas::jakarta_today();
            match run_guarded(&state, date).await {
                Ok(report) if report.locked => {
                    tracing::info!("prewarm dilewati: lock harga masih dipegang run lain")
                }
                Ok(report) => tracing::info!(
                    status = report.status,
                    rows = report.rows,
                    synthetic = report.synthetic_written,
                    cached = report.cached,
                    "prewarm harian selesai"
                ),
                Err(err) => tracing::warn!(%err, "prewarm harian gagal"),
            }
        }
    });
}

pub fn wib_clock(date: NaiveDate) -> DateTime<FixedOffset> {
    let wib = FixedOffset::east_opt(7 * 3600).expect("WIB offset");
    wib.with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
        .single()
        .expect("valid midnight")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_run_is_tomorrow_after_cutoff() {
        let now = Utc.with_ymd_and_hms(2026, 12, 8, 10, 0, 0).unwrap(); // 17:00 WIB
        let next = next_run_utc(now);
        assert_eq!(next, Utc.with_ymd_and_hms(2026, 12, 8, 22, 30, 0).unwrap());
    }

    #[test]
    fn next_run_is_today_before_cutoff() {
        let now = Utc.with_ymd_and_hms(2026, 12, 7, 20, 0, 0).unwrap(); // 03:00 WIB
        let next = next_run_utc(now);
        assert_eq!(next, Utc.with_ymd_and_hms(2026, 12, 7, 22, 30, 0).unwrap());
    }
}
