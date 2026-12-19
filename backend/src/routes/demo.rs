use std::sync::Arc;

use axum::extract::{Path, State};
use axum::Json;
use chrono::Utc;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct InjectBody {
    #[serde(alias = "scenario")]
    pub kind: String,
    pub target: Option<String>,
    pub magnitude: Option<f64>,
}

const KINDS: &[&str] = &[
    "PRICE_SPIKE",
    "PRICE_CRASH",
    "STORM",
    "DELAY",
    "HUB_CLOSED",
    "API_LATENCY",
];

async fn redis_set(state: &AppState, key: String, value: String, ttl_seconds: Option<i64>) {
    let Some(redis) = state.redis.as_deref() else {
        return;
    };
    use fred::interfaces::KeysInterface;
    use fred::types::Expiration;
    let _: Result<(), _> = redis
        .set(key, value, ttl_seconds.map(Expiration::EX), None, false)
        .await;
}

pub async fn is_offline(state: &AppState) -> bool {
    let Some(redis) = state.redis.as_deref() else {
        return false;
    };
    use fred::interfaces::KeysInterface;
    redis
        .get::<Option<String>, _>("demo:offline")
        .await
        .ok()
        .flatten()
        .is_some()
}

/// POST /api/demo/inject — six stress-test injectors (PRD §3.5). Every injected
/// value is stored under `demo:*` and labelled SIMULASI by the readers.
pub async fn inject(
    State(state): State<Arc<AppState>>,
    Json(body): Json<InjectBody>,
) -> Result<Json<Value>, AppError> {
    let kind = body.kind.to_uppercase();
    if !KINDS.contains(&kind.as_str()) {
        return Err(AppError::BadRequest(format!(
            "injector tidak dikenal: {} (pilihan: {})",
            body.kind,
            KINDS.join(", ")
        )));
    }
    let magnitude = body.magnitude.unwrap_or(0.0);
    if !magnitude.is_finite() {
        return Err(AppError::BadRequest(
            "magnitude harus berupa angka finite".into(),
        ));
    }
    if magnitude.abs() > 3000.0 {
        return Err(AppError::BadRequest(
            "magnitude di luar rentang yang diizinkan".into(),
        ));
    }
    let target = body.target.clone();
    let detail = match kind.as_str() {
        "PRICE_SPIKE" | "PRICE_CRASH" => {
            let pct = if magnitude.abs() < 0.01 {
                0.4
            } else {
                magnitude
            };
            let multiplier = if kind == "PRICE_SPIKE" {
                1.0 + pct
            } else {
                (1.0 - pct).max(0.2)
            };
            let commodity = target
                .as_deref()
                .and_then(|t| t.parse::<i16>().ok())
                .unwrap_or(1);
            let hubs: Vec<(String,)> = sqlx::query_as("SELECT code FROM hubs WHERE is_market")
                .fetch_all(&state.db)
                .await?;
            for (code,) in &hubs {
                let base: Option<Decimal> = sqlx::query_scalar(
                    r#"SELECT price_per_kg FROM regional_market_prices
                       WHERE commodity_id = $1 AND hub_id = (SELECT id FROM hubs WHERE code = $2)
                       ORDER BY price_date DESC LIMIT 1"#,
                )
                .bind(commodity)
                .bind(code)
                .fetch_optional(&state.db)
                .await?;
                if let Some(base) = base {
                    let price = (base
                        * Decimal::from_f64_retain(multiplier).unwrap_or(Decimal::ONE))
                    .round_dp(2);
                    redis_set(
                        &state,
                        format!("demo:override:price:{commodity}:{code}"),
                        price.to_string(),
                        Some(900),
                    )
                    .await;
                }
            }
            json!({
                "commodity_id": commodity,
                "multiplier": multiplier,
                "hubs": hubs.len(),
            })
        }
        "STORM" => {
            let level = if magnitude <= 0.0 {
                0.8
            } else {
                magnitude.clamp(0.1, 1.0)
            };
            redis_set(
                &state,
                "demo:weather:storm".into(),
                level.to_string(),
                Some(900),
            )
            .await;
            json!({"storm_level": level})
        }
        "DELAY" => {
            let hours = if magnitude <= 0.0 {
                8.0
            } else {
                magnitude.clamp(1.0, 48.0)
            };
            let rows: Vec<(uuid::Uuid,)> = match target.as_deref() {
                Some(t) => {
                    sqlx::query_as("SELECT id FROM shipments WHERE ref_code = $1 OR id::text = $1")
                        .bind(t)
                        .fetch_all(&state.db)
                        .await?
                }
                None => sqlx::query_as(
                    "SELECT id FROM shipments WHERE status IN ('PLANNED','IN_TRANSIT','AT_RISK')",
                )
                .fetch_all(&state.db)
                .await?,
            };
            for (id,) in &rows {
                sqlx::query(
                    r#"UPDATE shipments SET eta = eta + make_interval(secs => $2),
                         risk_score = LEAST(100, risk_score + 20), updated_at = now()
                       WHERE id = $1"#,
                )
                .bind(id)
                .bind(hours * 3600.0)
                .execute(&state.db)
                .await?;
            }
            json!({"delay_hours": hours, "shipments": rows.len()})
        }
        "HUB_CLOSED" => {
            let code = target.unwrap_or_else(|| "SMG".into()).to_uppercase();
            redis_set(
                &state,
                format!("demo:hub_closed:{code}"),
                "1".into(),
                Some(900),
            )
            .await;
            json!({"hub_code": code})
        }
        "API_LATENCY" => {
            let ms = if magnitude <= 0.0 {
                800.0
            } else {
                magnitude.clamp(50.0, 3000.0)
            };
            redis_set(
                &state,
                "demo:api_latency".into(),
                (ms as i64).to_string(),
                Some(120),
            )
            .await;
            json!({"latency_ms": ms})
        }
        _ => unreachable!(),
    };

    sqlx::query(
        r#"INSERT INTO demo_injections (kind, target, magnitude, payload)
           VALUES ($1,$2,$3,$4)"#,
    )
    .bind(&kind)
    .bind(&body.target)
    .bind(Decimal::from_f64_retain(magnitude).unwrap_or_default())
    .bind(&detail)
    .execute(&state.db)
    .await?;

    let scan = if matches!(kind.as_str(), "STORM" | "DELAY" | "HUB_CLOSED") {
        crate::routes::shipments::scan_all_for_tenant(state.clone(), crate::auth::DEFAULT_TENANT_ID)
            .await
            .ok()
            .map(|Json(v)| v)
    } else {
        None
    };

    Ok(Json(json!({
        "kind": kind,
        "target": body.target,
        "detail": detail,
        "simulated": true,
        "auto_scan": scan,
        "at": Utc::now(),
    })))
}

type InjectionLogRow = (
    i64,
    String,
    Option<String>,
    Decimal,
    Value,
    chrono::DateTime<Utc>,
);

/// GET /api/demo/injections — the SIMULASI log shown in the UI.
pub async fn injections(State(state): State<Arc<AppState>>) -> Result<Json<Value>, AppError> {
    let rows: Vec<InjectionLogRow> = sqlx::query_as(
        r#"SELECT id, kind, target, magnitude, payload, created_at
               FROM demo_injections ORDER BY id DESC LIMIT 30"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "injections": rows.into_iter().map(|r| json!({
            "id": r.0, "kind": r.1, "target": r.2,
            "magnitude": r.3.to_string(), "detail": r.4, "created_at": r.5
        })).collect::<Vec<_>>()
    })))
}

/// POST /api/demo/offline-mode — `{"enabled":true}` stops live price refreshes so
/// the resolver serves cache/snapshot rows only.
pub async fn offline_mode(
    State(state): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let enabled = body.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let Some(redis) = state.redis.as_deref() else {
        return Err(AppError::Unavailable(
            "Redis tidak aktif; mode offline-cache butuh Redis".into(),
        ));
    };
    use fred::interfaces::KeysInterface;
    if enabled {
        let _: Result<(), _> = redis.set("demo:offline", "1", None, None, false).await;
    } else {
        let _: Result<i64, _> = redis.del("demo:offline").await;
    }
    Ok(Json(json!({
        "offline": enabled,
        "mode": if enabled { "OFFLINE_CACHE" } else { "ONLINE" },
        "label": "SIMULASI",
    })))
}

fn preset(id: &str) -> Option<Value> {
    let value = match id.to_uppercase().as_str() {
        "P1" => json!({
            "id": "P1",
            "label": "Cabai Brebes → Jakarta",
            "description": "Arbitrase cabai rawit merah dari sentra Brebes ke Pasar Induk Kramat Jati.",
            "form": {
                "commodity_id": 1,
                "qty_kg": 2000,
                "cost_per_kg": 28000,
                "origin_hub_code": "BRB",
                "vehicle": "reefer_truck"
            },
            "injectors": [],
        }),
        "P2" => json!({
            "id": "P2",
            "label": "Cakalang Bitung + STORM",
            "description": "Ikan cakalang dari Bitung diterjang gelombang tinggi; Mode 2 menyiapkan salvage.",
            "form": {
                "commodity_id": 4,
                "qty_kg": 5000,
                "cost_per_kg": 21000,
                "origin_hub_code": "BTL",
                "vehicle": "reefer_ship"
            },
            "injectors": [{"kind": "STORM", "magnitude": 0.85}],
        }),
        "P3" => json!({
            "id": "P3",
            "label": "Sayur Batu → Banjarmasin + SPIKE",
            "description": "Harga sayur melonjak di Banjarmasin saat pengiriman berjalan.",
            "form": {
                "commodity_id": 3,
                "qty_kg": 5000,
                "cost_per_kg": 9000,
                "origin_hub_code": "BATU",
                "vehicle": "reefer_truck"
            },
            "injectors": [{"kind": "PRICE_SPIKE", "target": "3", "magnitude": 0.45}],
        }),
        "P4" => json!({
            "id": "P4",
            "label": "Susu Bandung → Pontianak + DELAY + HUB_CLOSED",
            "description": "Susu segar terlambat dan pasar tujuan ditutup; bandingkan opsi pengalihan.",
            "form": {
                "commodity_id": 8,
                "qty_kg": 800,
                "cost_per_kg": 16000,
                "origin_hub_code": "BDG",
                "vehicle": "reefer_truck"
            },
            "injectors": [
                {"kind": "DELAY", "magnitude": 8.0},
                {"kind": "HUB_CLOSED", "target": "PTK"}
            ],
        }),
        _ => return None,
    };
    Some(value)
}

/// POST /api/demo/preset/{id} — applies the preset injectors and returns the
/// form prefill used by the dashboard.
pub async fn apply_preset(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let Some(config) = preset(&id) else {
        return Err(AppError::NotFound);
    };
    let mut applied = Vec::new();
    if let Some(list) = config.get("injectors").and_then(Value::as_array) {
        for item in list {
            let body = InjectBody {
                kind: item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                target: item
                    .get("target")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                magnitude: item.get("magnitude").and_then(Value::as_f64),
            };
            let Json(result) = inject(State(state.clone()), Json(body)).await?;
            applied.push(result);
        }
    }
    Ok(Json(json!({
        "preset": config,
        "applied": applied,
        "label": "SIMULASI",
    })))
}

/// POST /api/demo/reset — stop runs, truncate mutable tables in one transaction,
/// re-seed, and clear demo Redis keys. Target: under three seconds.
pub async fn reset(State(state): State<Arc<AppState>>) -> Result<Json<Value>, AppError> {
    let started = std::time::Instant::now();

    if let Some(redis) = state.redis.as_deref() {
        use fred::interfaces::KeysInterface;
        let _: Result<i64, _> = redis
            .del(vec![
                "run_queue".to_string(),
                "lock:price-refresh".to_string(),
                "demo:weather:storm".to_string(),
                "demo:offline".to_string(),
                "demo:api_latency".to_string(),
            ])
            .await;

        // Clear transient demo/injector/approval keys without KEYS.
        use futures::TryStreamExt;
        for pattern in [
            "demo:*",
            "watch:*",
            "lock:*",
            "approval:token:*",
            "wa:token:*",
        ] {
            let keys: Vec<String> = redis
                .scan_buffered(pattern, Some(200), None)
                .map_ok(|key| key.into_string().unwrap_or_default())
                .try_filter(|key| futures::future::ready(!key.is_empty()))
                .try_collect()
                .await
                .unwrap_or_default();
            if !keys.is_empty() {
                let _: Result<i64, _> = redis.del(keys).await;
            }
        }
        let _: Result<i64, _> = redis.del(crate::agent::watchdog::WATCH_DUE).await;
    }

    crate::seed::reset_and_seed(&state.db)
        .await
        .map_err(|err| AppError::Internal(format!("reset gagal: {err}")))?;

    Ok(Json(json!({
        "ok": true,
        "elapsed_ms": started.elapsed().as_millis(),
        "shipments": 6,
        "label": "SIMULASI",
    })))
}
