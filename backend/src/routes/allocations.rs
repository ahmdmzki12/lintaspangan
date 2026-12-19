use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::agent::geo::haversine_km;
use crate::agent::orchestrator;
use crate::auth::AuthUser;
use crate::domain::baseline::{traditional_baseline, MarketQuote};
use crate::error::AppError;
use crate::routes::shipments::ManifestItemInput;
use crate::state::AppState;
use crate::worker::{self, RunJob};

const VEHICLES: &[&str] = &[
    "auto",
    "reefer_truck",
    "pickup_box",
    "reefer_ship",
    "multimodal",
];

#[derive(Debug, Deserialize)]
pub struct AnalyzeRequest {
    pub commodity_id: i16,
    /// Accepts a JSON string or number because the UI serialises Decimal strings.
    pub qty_kg: Decimal,
    pub cost_per_kg: Decimal,
    pub origin_hub_code: String,
    pub vehicle: String,
    pub ready_at: Option<DateTime<Utc>>,
    pub manifest: Option<Vec<ManifestItemInput>>,
}

#[derive(Debug, Serialize)]
pub struct AnalyzeResponse {
    pub allocation_id: Uuid,
    pub run_id: Uuid,
    pub ref_code: String,
    pub queued: bool,
}

/// POST /api/allocations/analyze — validate, persist, enqueue.
pub async fn analyze(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Json(req): Json<AnalyzeRequest>,
) -> Result<impl IntoResponse, AppError> {
    if req.qty_kg <= Decimal::ZERO {
        return Err(AppError::BadRequest("qty_kg harus > 0".into()));
    }
    if req.cost_per_kg < Decimal::ZERO {
        return Err(AppError::BadRequest(
            "cost_per_kg tidak boleh negatif".into(),
        ));
    }
    if !VEHICLES.contains(&req.vehicle.as_str()) {
        return Err(AppError::BadRequest(format!(
            "vehicle harus salah satu dari {VEHICLES:?}"
        )));
    }

    let hub: Option<(i16,)> = sqlx::query_as("SELECT id FROM hubs WHERE code = $1 AND is_active")
        .bind(&req.origin_hub_code)
        .fetch_optional(&state.db)
        .await?;
    let Some((origin_hub_id,)) = hub else {
        return Err(AppError::BadRequest("hub asal tidak ditemukan".into()));
    };

    let exists: Option<(i16,)> = sqlx::query_as("SELECT id FROM commodities WHERE id = $1")
        .bind(req.commodity_id)
        .fetch_optional(&state.db)
        .await?;
    if exists.is_none() {
        return Err(AppError::BadRequest("komoditas tidak ditemukan".into()));
    }

    let ref_code = format!(
        "ALC-{}-{}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        &Uuid::new_v4().simple().to_string()[..6]
    );
    let ready_at = req.ready_at.unwrap_or_else(Utc::now);
    if ready_at < Utc::now() - chrono::Duration::hours(1) {
        return Err(AppError::BadRequest(
            "ready_at tidak boleh lebih dari 1 jam ke belakang".into(),
        ));
    }

    let manifest_json = match req.manifest.as_ref().filter(|m| !m.is_empty()) {
        Some(items) => {
            let mut rows = Vec::new();
            for item in items {
                if item.qty_kg <= Decimal::ZERO {
                    continue;
                }
                let name: Option<(String,)> =
                    sqlx::query_as("SELECT name FROM commodities WHERE id = $1")
                        .bind(item.commodity_id)
                        .fetch_optional(&state.db)
                        .await?;
                if let Some((cname,)) = name {
                    rows.push(json!({
                        "commodity_id": item.commodity_id,
                        "name": cname,
                        "qty_kg": item.qty_kg.to_string(),
                    }));
                }
            }
            serde_json::Value::Array(rows)
        }
        None => serde_json::Value::Array(Vec::new()),
    };

    let allocation_id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO allocations
             (ref_code, commodity_id, origin_hub_id, qty_kg, cost_per_kg, vehicle_kind, ready_at, status, tenant_id, created_by_user_id, manifest)
           VALUES ($1,$2,$3,$4,$5,$6,$7,'ANALYZING',$8,$9,$10)
           RETURNING id"#,
    )
    .bind(&ref_code)
    .bind(req.commodity_id)
    .bind(origin_hub_id)
    .bind(req.qty_kg)
    .bind(req.cost_per_kg)
    .bind(&req.vehicle)
    .bind(ready_at)
    .bind(user.tenant_id)
    .bind(user.id)
    .bind(&manifest_json)
    .fetch_one(&state.db)
    .await?;

    let run_id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO agent_runs (arbitrage_mode, allocation_id, trigger, state)
           VALUES ('PRE_DISPATCH',$1,'MANUAL','DECOMPOSING')
           RETURNING id"#,
    )
    .bind(allocation_id)
    .fetch_one(&state.db)
    .await?;

    let _ = crate::agent::events::append(
        &state.db,
        state.redis.as_deref(),
        &state.events,
        run_id,
        "allocation.created",
        json!({
            "allocation_id": allocation_id,
            "ref_code": ref_code,
            "commodity_id": req.commodity_id,
            "origin_hub_code": req.origin_hub_code,
            "qty_kg": req.qty_kg.to_string(),
            "vehicle": req.vehicle,
        }),
    )
    .await;

    let job = RunJob {
        run_id,
        allocation_id,
    };
    let queued = match state.redis.as_deref() {
        Some(redis) => match worker::enqueue(redis, &job).await {
            Ok(()) => true,
            Err(err) => {
                tracing::warn!(%err, "enqueue gagal; menjalankan inline");
                run_inline(state.clone(), run_id);
                false
            }
        },
        None => {
            run_inline(state.clone(), run_id);
            false
        }
    };

    Ok((
        StatusCode::ACCEPTED,
        Json(AnalyzeResponse {
            allocation_id,
            run_id,
            ref_code,
            queued,
        }),
    ))
}

fn run_inline(state: Arc<AppState>, run_id: Uuid) {
    let tx = state.events.clone();
    tokio::spawn(async move {
        if let Err(err) = orchestrator::drive_pre_dispatch(state, tx, run_id).await {
            tracing::warn!(%err, %run_id, "run inline gagal");
        }
    });
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub limit: Option<i64>,
}

/// GET /api/allocations — newest first, one row per allocation.
#[allow(clippy::type_complexity)]
pub async fn list(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let limit = q.limit.unwrap_or(25).clamp(1, 100);
    let rows: Vec<(
        Uuid,
        String,
        i16,
        String,
        String,
        Decimal,
        Decimal,
        String,
        String,
        DateTime<Utc>,
        Option<Uuid>,
        Option<String>,
    )> = sqlx::query_as(
        r#"SELECT * FROM (
             SELECT DISTINCT ON (a.id)
                    a.id, a.ref_code, a.commodity_id, c.name, h.code, a.qty_kg, a.cost_per_kg,
                    a.vehicle_kind, a.status::text, a.created_at, r.id, r.state::text
             FROM allocations a
             JOIN commodities c ON c.id = a.commodity_id
             JOIN hubs h ON h.id = a.origin_hub_id
             LEFT JOIN LATERAL (
               SELECT id, state FROM agent_runs
               WHERE allocation_id = a.id ORDER BY started_at DESC LIMIT 1
             ) r ON TRUE
             WHERE a.tenant_id = $2
             ORDER BY a.id, a.created_at DESC
           ) recent
           ORDER BY created_at DESC
           LIMIT $1"#,
    )
    .bind(limit)
    .bind(user.tenant_id)
    .fetch_all(&state.db)
    .await?;

    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.0,
                "ref_code": r.1,
                "commodity_id": r.2,
                "commodity": r.3,
                "origin_hub_code": r.4,
                "qty_kg": r.5.to_string(),
                "cost_per_kg": r.6.to_string(),
                "vehicle": r.7,
                "status": r.8,
                "created_at": r.9,
                "run_id": r.10,
                "run_state": r.11,
            })
        })
        .collect();
    Ok(Json(json!({ "allocations": items })))
}

/// GET /api/allocations/:id — full evidence for one run.
#[allow(clippy::type_complexity)]
pub async fn get_one(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let allocation: Option<(
        Uuid,
        String,
        i16,
        String,
        String,
        Decimal,
        Decimal,
        String,
        String,
        DateTime<Utc>,
        serde_json::Value,
    )> = sqlx::query_as(
        r#"SELECT a.id, a.ref_code, a.commodity_id, c.name, h.code, a.qty_kg,
                  a.cost_per_kg, a.vehicle_kind, a.status::text, a.created_at, a.manifest
           FROM allocations a
           JOIN commodities c ON c.id = a.commodity_id
           JOIN hubs h ON h.id = a.origin_hub_id
           WHERE a.id = $1 AND a.tenant_id = $2"#,
    )
    .bind(id)
    .bind(user.tenant_id)
    .fetch_optional(&state.db)
    .await?;
    let Some(a) = allocation else {
        return Err(AppError::NotFound);
    };

    let run: Option<(
        Uuid,
        String,
        Option<String>,
        Option<DateTime<Utc>>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT id, state::text, summary, finished_at, plan->>'rationale'
             FROM agent_runs WHERE allocation_id = $1 ORDER BY started_at DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;

    let candidates: Vec<crate::routes::CandidateRow> = sqlx::query_as(
        r#"SELECT ac.id, h.code AS hub_code, h.city AS city, ac.leg_kind, ac.price_per_kg,
                  ac.price_source::text AS price_source, ac.price_age_s,
                  ac.distance_km, ac.duration_h, ac.qty_arrive_kg, ac.shrinkage_kg,
                  ac.remaining_hours_on_arrival, ac.unsold_kg, ac.quality_factor,
                  ac.revenue_idr, ac.transport_cost_idr, ac.handling_cost_idr,
                  ac.escrow_fee_idr, ac.net_margin_idr, ac.margin_pct,
                  COALESCE(ac.rank, 0)::smallint AS rank, ac.policy_passed,
                  COALESCE(ac.policy_notes, '[]'::jsonb) AS policy_notes
           FROM allocation_candidates ac
           JOIN hubs h ON h.id = ac.dest_hub_id
           WHERE ac.allocation_id = $1
           ORDER BY ac.rank NULLS LAST, ac.net_margin_idr DESC"#,
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    let candidate_json: Vec<serde_json::Value> = candidates
        .into_iter()
        .map(|c| {
            json!({
                "id": c.id,
                "hub_code": c.hub_code,
                "city": c.city,
                "leg_kind": c.leg_kind,
                "price_per_kg": c.price_per_kg.to_string(),
                "source": c.price_source,
                "age_seconds": c.price_age_s,
                "distance_km": c.distance_km.to_string(),
                "duration_h": c.duration_h.to_string(),
                "qty_arrive_kg": c.qty_arrive_kg.to_string(),
                "shrinkage_kg": c.shrinkage_kg.to_string(),
                "remaining_hours_on_arrival": c.remaining_hours_on_arrival.to_string(),
                "unsold_kg": c.unsold_kg.to_string(),
                "quality_factor": c.quality_factor.to_string(),
                "revenue_idr": c.revenue_idr.to_string(),
                "transport_cost_idr": c.transport_cost_idr.to_string(),
                "handling_cost_idr": c.handling_cost_idr.to_string(),
                "escrow_fee_idr": c.escrow_fee_idr.to_string(),
                "net_margin_idr": c.net_margin_idr.to_string(),
                "margin_pct": c.margin_pct.to_string(),
                "rank": c.rank,
                "policy_passed": c.policy_passed,
                "policy_notes": c.policy_notes,
            })
        })
        .collect();

    let mut approval_id: Option<Uuid> = match &run {
        Some(r) => {
            sqlx::query_scalar(
                r#"SELECT id FROM approvals WHERE run_id = $1 AND status = 'PENDING'
               ORDER BY created_at DESC LIMIT 1"#,
            )
            .bind(r.0)
            .fetch_optional(&state.db)
            .await?
        }
        None => None,
    };
    if approval_id.is_none() {
        approval_id = sqlx::query_scalar(
            r#"SELECT ap.id FROM approvals ap
               JOIN agent_runs r ON r.id = ap.run_id
               WHERE r.allocation_id = $1 ORDER BY ap.created_at DESC LIMIT 1"#,
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    }

    let shipment_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM shipments WHERE allocation_id = $1 ORDER BY departed_at DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;

    let baseline = load_baseline(&state, id, a.2).await?;

    Ok(Json(json!({
        "id": a.0,
        "ref_code": a.1,
        "commodity_id": a.2,
        "commodity": a.3,
        "origin_hub_code": a.4,
        "qty_kg": a.5.to_string(),
        "cost_per_kg": a.6.to_string(),
        "vehicle": a.7,
        "status": a.8,
        "created_at": a.9,
        "manifest": a.10,
        "shipment_id": shipment_id,
        "approval_id": approval_id,
        "run": run.map(|r| json!({
            "id": r.0,
            "state": r.1,
            "summary": r.2,
            "finished_at": r.3,
            "rationale": r.4,
        })),
        "baseline": baseline,
        "candidates": candidate_json,
    })))
}

/// Traditional-market comparator from the nearest hub quote. Pure arithmetic
/// lives in `domain/baseline.rs`; this only picks the nearest quote.
#[allow(clippy::type_complexity)]
async fn load_baseline(
    state: &AppState,
    allocation_id: Uuid,
    commodity_id: i16,
) -> Result<Option<serde_json::Value>, AppError> {
    let origin: Option<(f64, f64, Decimal)> = sqlx::query_as(
        r#"SELECT h.lat, h.lon, c.handling_per_kg
           FROM allocations a
           JOIN hubs h ON h.id = a.origin_hub_id
           JOIN commodities c ON c.id = a.commodity_id
           WHERE a.id = $1"#,
    )
    .bind(allocation_id)
    .fetch_optional(&state.db)
    .await?;
    let Some((origin_lat, origin_lon, handling_per_kg)) = origin else {
        return Ok(None);
    };

    let quantity: Option<(Decimal, Decimal)> =
        sqlx::query_as("SELECT qty_kg, cost_per_kg FROM allocations WHERE id = $1")
            .bind(allocation_id)
            .fetch_optional(&state.db)
            .await?;
    let Some((qty_kg, cost_per_kg)) = quantity else {
        return Ok(None);
    };

    let quotes: Vec<(String, String, f64, f64, Decimal)> = sqlx::query_as(
        r#"SELECT DISTINCT ON (p.hub_id) h.code, h.city, h.lat, h.lon, p.price_per_kg
           FROM regional_market_prices p
           JOIN hubs h ON h.id = p.hub_id
           WHERE p.commodity_id = $1
             AND p.price_date >= (CURRENT_DATE - INTERVAL '7 days')
           ORDER BY p.hub_id, p.price_date DESC, p.fetched_at DESC"#,
    )
    .bind(commodity_id)
    .fetch_all(&state.db)
    .await?;

    let nearest = quotes
        .into_iter()
        .map(|(hub_code, city, lat, lon, price_per_kg)| {
            (
                haversine_km((origin_lat, origin_lon), (lat, lon)),
                MarketQuote {
                    hub_code,
                    city,
                    price_per_kg,
                },
            )
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));

    Ok(nearest.map(|(_, quote)| {
        let baseline = traditional_baseline(qty_kg, cost_per_kg, handling_per_kg, &quote);
        json!({
            "label": "Jual di pasar tradisional terdekat",
            "hub_code": baseline.hub_code,
            "city": baseline.city,
            "price_per_kg": baseline.price_per_kg.to_string(),
            "net_margin_idr": baseline.net_margin_idr.to_string(),
        })
    }))
}
