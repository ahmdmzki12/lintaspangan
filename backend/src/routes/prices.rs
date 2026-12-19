use axum::extract::{Query, State};
use axum::Json;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::error::AppError;
use crate::providers::price::{bapanas, prewarm};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct PriceQuery {
    pub commodity_id: i16,
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PriceRow {
    pub hub_code: String,
    pub hub_city: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub price_per_kg: rust_decimal::Decimal,
    pub price_date: NaiveDate,
    pub source: String,
    pub age_seconds: i64,
    /// Public provider behind a SNAPSHOT row (`BAPANAS` / `PIHPS`).
    pub provider: Option<String>,
    /// Commodity name at the source; may be a proxy, e.g. Ikan Tongkol.
    pub provider_commodity: Option<String>,
    pub proxy: Option<bool>,
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PriceQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let rows = sqlx::query_as::<_, PriceRow>(
        r#"SELECT h.code AS hub_code,
                  h.city AS hub_city,
                  p.price_per_kg,
                  p.price_date,
                  p.source::text AS source,
                  CASE
                    WHEN p.source IN ('SNAPSHOT', 'SYNTHETIC_REF')
                      THEN EXTRACT(EPOCH FROM (now() - (p.price_date::timestamp AT TIME ZONE 'Asia/Jakarta')))::bigint
                    ELSE EXTRACT(EPOCH FROM (now() - p.fetched_at))::bigint
                  END AS age_seconds,
                  p.raw->>'provider' AS provider,
                  p.raw->>'provider_commodity' AS provider_commodity,
                  (p.raw->>'proxy')::boolean AS proxy
           FROM regional_market_prices p
           JOIN hubs h ON h.id = p.hub_id
           WHERE p.commodity_id = $1
             AND p.price_date = COALESCE(
                   $2,
                   (SELECT max(price_date) FROM regional_market_prices WHERE commodity_id = $1)
                 )
           ORDER BY h.city"#,
    )
    .bind(q.commodity_id)
    .bind(q.date)
    .fetch_all(&state.db)
    .await?;

    let date = rows
        .first()
        .map(|r| r.price_date)
        .unwrap_or_else(|| q.date.unwrap_or_else(|| chrono::Utc::now().date_naive()));

    let providers: BTreeSet<String> = rows.iter().filter_map(|r| r.provider.clone()).collect();
    let provider = match providers.len() {
        0 => None,
        1 => providers.into_iter().next(),
        _ => Some("BAPANAS+PIHPS".to_string()),
    };
    let snapshot = rows.iter().any(|r| r.source == "SNAPSHOT");

    Ok(Json(serde_json::json!({
        "commodity_id": q.commodity_id,
        "date": date,
        "prices": rows,
        "snapshot": snapshot,
        "provider": provider,
        "coverage": rows.iter().filter(|r| r.source == "SNAPSHOT").count(),
    })))
}

#[derive(Debug, Deserialize)]
pub struct RefreshQuery {
    /// Optional Jakarta date; defaults to today in WIB.
    pub date: Option<NaiveDate>,
}

/// Fetch the public Bapanas consumer-price series and upsert SNAPSHOT rows.
/// Partial failures are reported in the body so the demo can stay honest.
pub async fn refresh(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RefreshQuery>,
) -> Result<Json<bapanas::RefreshReport>, AppError> {
    let date = q.date.unwrap_or_else(bapanas::jakarta_today);

    if crate::routes::demo::is_offline(&state).await {
        return Ok(Json(bapanas::RefreshReport {
            date,
            status: "offline_cache",
            rows: 0,
            bapanas_rows: 0,
            pihps_rows: 0,
            pihps_date: None,
            hubs: 0,
            commodities: 0,
            provinces_ok: 0,
            provinces_failed: 0,
            coverage: Default::default(),
            errors: vec!["Mode offline-cache aktif: memakai snapshot/cache".into()],
        }));
    }

    let Some(redis) = state.redis.as_deref() else {
        let report = bapanas::refresh_snapshots(&state.db, date)
            .await
            .map_err(|err| AppError::Internal(format!("refresh Bapanas gagal: {err}")))?;
        return Ok(Json(report));
    };

    let owner = uuid::Uuid::new_v4().to_string();
    if !prewarm::acquire_lock(redis, &owner).await {
        return Ok(Json(bapanas::RefreshReport {
            date,
            status: "locked",
            rows: 0,
            bapanas_rows: 0,
            pihps_rows: 0,
            pihps_date: None,
            hubs: 0,
            commodities: 0,
            provinces_ok: 0,
            provinces_failed: 0,
            coverage: Default::default(),
            errors: Vec::new(),
        }));
    }
    let result = bapanas::refresh_snapshots(&state.db, date).await;
    prewarm::release_lock(redis, &owner).await;
    let report =
        result.map_err(|err| AppError::Internal(format!("refresh Bapanas gagal: {err}")))?;
    Ok(Json(report))
}
