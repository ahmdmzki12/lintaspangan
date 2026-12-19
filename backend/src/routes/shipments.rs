use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::agent::contract::{draft_contract, ContractData};
use crate::agent::geo;
use crate::auth::AuthUser;
use crate::domain::money::idr;
use crate::error::AppError;
use crate::providers::bmkg;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ManifestItemInput {
    pub commodity_id: i16,
    pub qty_kg: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct CreateShipmentRequest {
    pub ref_code: Option<String>,
    pub origin_code: String,
    pub dest_code: String,
    pub vehicle: Option<String>,
    pub departed_at: Option<DateTime<Utc>>,
    pub status: Option<String>,
    pub manifest: Vec<ManifestItemInput>,
}

#[derive(Debug, sqlx::FromRow)]
struct ShipmentListRow {
    id: Uuid,
    ref_code: String,
    commodity: String,
    origin_code: String,
    origin_city: String,
    dest_code: String,
    dest_city: String,
    qty_kg: Decimal,
    cargo_value: Decimal,
    departed_at: DateTime<Utc>,
    eta: DateTime<Utc>,
    status: String,
    risk_score: Decimal,
    remaining_shelf_h: Option<Decimal>,
    route_geojson: serde_json::Value,
    cur_lat: Option<f64>,
    cur_lon: Option<f64>,
    active_run_id: Option<Uuid>,
    active_run_state: Option<String>,
    origin_lat: f64,
    origin_lon: f64,
    dest_lat: f64,
    dest_lon: f64,
    wave_m: Option<Decimal>,
    wind_kmh: Option<Decimal>,
    weather_source: Option<String>,
    weather_simulated: Option<bool>,
    weather_at: Option<DateTime<Utc>>,
    vehicle_kind: String,
    manifest: serde_json::Value,
}

fn position(row: &ShipmentListRow) -> [f64; 2] {
    if let (Some(lat), Some(lon)) = (row.cur_lat, row.cur_lon) {
        return [lon, lat];
    }
    let total = (row.eta - row.departed_at).num_seconds().max(1) as f64;
    let elapsed = (Utc::now() - row.departed_at)
        .num_seconds()
        .clamp(0, total as i64) as f64;
    let t = (elapsed / total).clamp(0.0, 1.0);
    if let Some(coords) = row
        .route_geojson
        .get("coordinates")
        .and_then(|c| c.as_array())
    {
        let pts: Vec<[f64; 2]> = coords
            .iter()
            .filter_map(|p| {
                let arr = p.as_array()?;
                Some([arr.first()?.as_f64()?, arr.get(1)?.as_f64()?])
            })
            .collect();
        if pts.len() >= 2 {
            let scaled = t * (pts.len() - 1) as f64;
            let idx = (scaled.floor() as usize).min(pts.len() - 2);
            let frac = scaled - idx as f64;
            return [
                pts[idx][0] + (pts[idx + 1][0] - pts[idx][0]) * frac,
                pts[idx][1] + (pts[idx + 1][1] - pts[idx][1]) * frac,
            ];
        }
    }
    [
        row.origin_lon + (row.dest_lon - row.origin_lon) * t,
        row.origin_lat + (row.dest_lat - row.origin_lat) * t,
    ]
}

fn shipment_json(row: ShipmentListRow) -> serde_json::Value {
    let pos = position(&row);
    json!({
        "id": row.id,
        "ref_code": row.ref_code,
        "commodity": row.commodity,
        "origin_code": row.origin_code,
        "origin_city": row.origin_city,
        "dest_code": row.dest_code,
        "dest_city": row.dest_city,
        "qty_kg": row.qty_kg.to_string(),
        "cargo_value": row.cargo_value.to_string(),
        "departed_at": row.departed_at,
        "eta": row.eta,
        "status": row.status,
        "risk_score": row.risk_score.to_string(),
        "remaining_shelf_h": row.remaining_shelf_h.map(|v| v.to_string()),
        "route_geojson": row.route_geojson,
        "position": pos,
        "origin": [row.origin_lon, row.origin_lat],
        "destination": [row.dest_lon, row.dest_lat],
        "active_run_id": row.active_run_id,
        "active_run_state": row.active_run_state,
        "vehicle_kind": row.vehicle_kind,
        "manifest": row.manifest,
        "weather": row.wave_m.map(|wave| json!({
            "wave_m": wave.to_string(),
            "wind_kmh": row.wind_kmh.unwrap_or_default().to_string(),
            "source": row.weather_source.unwrap_or_else(|| "SIMULASI".into()),
            "simulated": row.weather_simulated.unwrap_or(true),
            "captured_at": row.weather_at,
        })),
    })
}

#[derive(Debug, sqlx::FromRow)]
struct ShipmentDetailRow {
    id: Uuid,
    ref_code: String,
    allocation_id: Option<Uuid>,
    candidate_id: Option<Uuid>,
    commodity: String,
    origin_code: String,
    origin_city: String,
    dest_code: String,
    dest_city: String,
    qty_kg: Decimal,
    cargo_value: Decimal,
    expected_revenue_idr: Decimal,
    departed_at: DateTime<Utc>,
    eta: DateTime<Utc>,
    status: String,
    risk_score: Decimal,
    remaining_shelf_h: Option<Decimal>,
    route_geojson: serde_json::Value,
    version: i32,
    vehicle_kind: String,
    manifest: serde_json::Value,
}

#[derive(Debug, sqlx::FromRow)]
struct OptionRow {
    id: Uuid,
    kind: String,
    buyer_id: Option<Uuid>,
    buyer_name: Option<String>,
    dest_hub_id: Option<i16>,
    dest_hub_code: Option<String>,
    dest_city: Option<String>,
    qty_kg: Decimal,
    revenue_idr: Decimal,
    transport_cost_idr: Decimal,
    handling_cost_idr: Decimal,
    escrow_fee_idr: Decimal,
    salvage_value_idr: Decimal,
    value_if_idle_idr: Decimal,
    loss_if_idle_idr: Decimal,
    salvage_gain_idr: Decimal,
    dp_amount: Decimal,
    remaining_hours_on_arrival: Decimal,
    quality_factor: Decimal,
    is_recommended: bool,
    policy_passed: bool,
    risk_label: Option<String>,
    route_geojson: Option<serde_json::Value>,
    approval_id: Option<Uuid>,
    approval_status: Option<String>,
}

/// GET /api/shipments — active fleet plus the newest weather/risk snapshot.
pub async fn list(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    let rows = sqlx::query_as::<_, ShipmentListRow>(
        r#"SELECT s.id, s.ref_code, c.name AS commodity,
                  oh.code AS origin_code, oh.city AS origin_city,
                  dh.code AS dest_code, dh.city AS dest_city,
                  s.qty_kg, s.cargo_value, s.departed_at, s.eta, s.status::text,
                  s.risk_score, s.remaining_shelf_h, s.route_geojson, s.cur_lat, s.cur_lon,
                  r.id AS active_run_id, r.state::text AS active_run_state,
                  oh.lat AS origin_lat, oh.lon AS origin_lon,
                  dh.lat AS dest_lat, dh.lon AS dest_lon,
                  w.wave_m, w.wind_kmh, w.source AS weather_source,
                  w.is_simulated AS weather_simulated, w.captured_at AS weather_at,
                  s.vehicle_kind, s.manifest
           FROM shipments s
           JOIN commodities c ON c.id = s.commodity_id
           JOIN hubs oh ON oh.id = s.origin_hub_id
           JOIN hubs dh ON dh.id = s.dest_hub_id
           LEFT JOIN LATERAL (
             SELECT id, state FROM agent_runs
             WHERE shipment_id = s.id AND arbitrage_mode = 'IN_TRANSIT_RESCUE'
               AND state NOT IN ('SETTLED','REJECTED','EXPIRED','FAILED','IDLE')
             ORDER BY started_at DESC LIMIT 1
           ) r ON TRUE
           LEFT JOIN LATERAL (
             SELECT wave_m, wind_kmh, source, is_simulated, captured_at
             FROM weather_snapshots WHERE shipment_id = s.id
             ORDER BY captured_at DESC LIMIT 1
           ) w ON TRUE
           WHERE s.tenant_id = $1 AND s.status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED')
           ORDER BY s.risk_score DESC, s.eta ASC
           LIMIT 50"#,
    )
    .bind(user.tenant_id)
    .fetch_all(&state.db)
    .await?;

    let items: Vec<serde_json::Value> = rows.into_iter().map(shipment_json).collect();
    Ok(Json(json!({"shipments": items})))
}

/// GET /api/shipments/:id — manifest plus T10 options and the pending approval.
type LatestRunRow = (Uuid, String, Option<DateTime<Utc>>, Option<String>);
type ShipmentPaymentRow = (
    String,
    String,
    String,
    Decimal,
    Option<String>,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
);

pub async fn get_one(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let row = sqlx::query_as::<_, ShipmentDetailRow>(
        r#"SELECT s.id, s.ref_code, s.allocation_id, s.candidate_id, c.name AS commodity,
                  oh.code AS origin_code, oh.city AS origin_city,
                  dh.code AS dest_code, dh.city AS dest_city,
                  s.qty_kg, s.cargo_value, s.expected_revenue_idr, s.departed_at, s.eta,
                  s.status::text, s.risk_score, s.remaining_shelf_h, s.route_geojson,
                  s.version, s.vehicle_kind, s.manifest
           FROM shipments s
           JOIN commodities c ON c.id = s.commodity_id
           JOIN hubs oh ON oh.id = s.origin_hub_id
           JOIN hubs dh ON dh.id = s.dest_hub_id
           WHERE s.id = $1 AND s.tenant_id = $2"#,
    )
    .bind(id)
    .bind(user.tenant_id)
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };

    let run: Option<LatestRunRow> = sqlx::query_as(
        r#"SELECT id, state::text, finished_at, plan->>'rationale'
           FROM agent_runs WHERE shipment_id = $1
           ORDER BY started_at DESC LIMIT 1"#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;

    let options = match run.as_ref() {
        Some((run_id, _, _, _)) => {
            sqlx::query_as::<_, OptionRow>(
                r#"SELECT o.id, o.kind::text, o.buyer_id, b.name AS buyer_name,
                          o.dest_hub_id, dh.code AS dest_hub_code, dh.city AS dest_city,
                          o.qty_kg, o.revenue_idr, o.transport_cost_idr, o.handling_cost_idr,
                          o.escrow_fee_idr, o.salvage_value_idr, o.value_if_idle_idr,
                          o.loss_if_idle_idr, o.salvage_gain_idr, o.dp_amount,
                          o.remaining_hours_on_arrival, o.quality_factor, o.is_recommended,
                          o.policy_passed,
                          o.policy_notes->0->>'code' AS risk_label,
                          o.route_geojson, ap.id AS approval_id, ap.status::text AS approval_status
                   FROM options o
                   LEFT JOIN buyers b ON b.id = o.buyer_id
                   LEFT JOIN hubs dh ON dh.id = o.dest_hub_id
                   LEFT JOIN LATERAL (
                     SELECT id, status FROM approvals
                     WHERE run_id = o.run_id
                     ORDER BY created_at DESC LIMIT 1
                   ) ap ON TRUE
                   WHERE o.run_id = $1
                   ORDER BY o.is_recommended DESC, o.salvage_gain_idr DESC"#,
            )
            .bind(run_id)
            .fetch_all(&state.db)
            .await?
        }
        None => Vec::new(),
    };

    #[allow(clippy::type_complexity)]
    let latest_weather: Option<(
        Decimal,
        Decimal,
        Decimal,
        String,
        bool,
        DateTime<Utc>,
        Option<serde_json::Value>,
    )> = sqlx::query_as(
        r#"SELECT wave_m, wind_kmh, risk_score, source, is_simulated, captured_at, payload
           FROM weather_snapshots
           WHERE shipment_id = $1
           ORDER BY captured_at DESC LIMIT 1"#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;

    let contracts: Vec<(Uuid, i32, String, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT id, version, body_md, created_at FROM contracts
           WHERE shipment_id = $1 ORDER BY version DESC"#,
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    let payments: Vec<ShipmentPaymentRow> = sqlx::query_as(
        r#"SELECT DISTINCT ON (t.order_id)
                  t.order_id, t.kind, t.status::text, t.amount_idr,
                  t.redirect_url, t.settled_at, t.created_at
               FROM transactions t
               LEFT JOIN approvals ap ON ap.id = t.approval_id
               LEFT JOIN agent_runs r ON r.id = ap.run_id
               WHERE t.shipment_id = $1
                  OR r.shipment_id = $1
                  OR (r.allocation_id IS NOT NULL
                      AND r.allocation_id = (SELECT allocation_id FROM shipments WHERE id = $1))
               ORDER BY t.order_id, t.created_at DESC"#,
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    let option_values: Vec<serde_json::Value> = options
        .into_iter()
        .map(|o| {
            json!({
                "id": o.id,
                "kind": o.kind,
                "buyer_id": o.buyer_id,
                "buyer_name": o.buyer_name,
                "dest_hub_id": o.dest_hub_id,
                "dest_hub_code": o.dest_hub_code,
                "dest_city": o.dest_city,
                "qty_kg": o.qty_kg.to_string(),
                "revenue_idr": o.revenue_idr.to_string(),
                "transport_cost_idr": o.transport_cost_idr.to_string(),
                "handling_cost_idr": o.handling_cost_idr.to_string(),
                "escrow_fee_idr": o.escrow_fee_idr.to_string(),
                "salvage_value_idr": o.salvage_value_idr.to_string(),
                "value_if_idle_idr": o.value_if_idle_idr.to_string(),
                "loss_if_idle_idr": o.loss_if_idle_idr.to_string(),
                "salvage_gain_idr": o.salvage_gain_idr.to_string(),
                "dp_amount": o.dp_amount.to_string(),
                "remaining_hours_on_arrival": o.remaining_hours_on_arrival.to_string(),
                "quality_factor": o.quality_factor.to_string(),
                "recommended": o.is_recommended,
                "policy_passed": o.policy_passed,
                "risk": o.risk_label,
                "route_geojson": o.route_geojson,
                "approval_id": o.approval_id,
                "approval_status": o.approval_status,
            })
        })
        .collect();
    let contract_values: Vec<serde_json::Value> = contracts
        .into_iter()
        .map(|c| json!({"id": c.0, "version": c.1, "body_md": c.2, "created_at": c.3}))
        .collect();
    let mut payment_values: Vec<serde_json::Value> = payments
        .into_iter()
        .map(|p| {
            let simulated = p.4.as_deref().is_some_and(|u| u.starts_with("/?"));
            json!({
                "order_id": p.0,
                "kind": p.1,
                "status": p.2,
                "amount_idr": p.3.to_string(),
                "redirect_url": p.4,
                "settled_at": p.5,
                "created_at": p.6,
                "simulated": simulated,
            })
        })
        .collect();
    payment_values.sort_by(|a, b| {
        b["created_at"]
            .as_str()
            .unwrap_or("")
            .cmp(a["created_at"].as_str().unwrap_or(""))
    });

    Ok(Json(json!({
        "id": row.id,
        "ref_code": row.ref_code,
        "allocation_id": row.allocation_id,
        "candidate_id": row.candidate_id,
        "commodity": row.commodity,
        "origin_code": row.origin_code,
        "origin_city": row.origin_city,
        "dest_code": row.dest_code,
        "dest_city": row.dest_city,
        "qty_kg": row.qty_kg.to_string(),
        "cargo_value": row.cargo_value.to_string(),
        "expected_revenue_idr": row.expected_revenue_idr.to_string(),
        "departed_at": row.departed_at,
        "eta": row.eta,
        "status": row.status,
        "risk_score": row.risk_score.to_string(),
        "remaining_shelf_h": row.remaining_shelf_h.map(|v| v.to_string()),
        "route_geojson": row.route_geojson,
        "version": row.version,
        "vehicle_kind": row.vehicle_kind,
        "manifest": row.manifest,
        "run": run.map(|r| json!({
            "id": r.0, "state": r.1, "finished_at": r.2, "rationale": r.3
        })),
        "options": option_values,
        "contracts": contract_values,
        "payments": payment_values,
        "weather": latest_weather.map(|w| json!({
            "wave_m": w.0.to_string(),
            "wind_kmh": w.1.to_string(),
            "risk_score": w.2.to_string(),
            "source": w.3,
            "simulated": w.4,
            "captured_at": w.5,
            "payload": w.6,
        })),
    })))
}

/// POST /api/shipments/:id/scan — force a Mode 2 run.
pub async fn scan(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let owned: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM shipments WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(user.tenant_id)
            .fetch_optional(&state.db)
            .await?;
    if owned.is_none() {
        return Err(AppError::NotFound);
    }
    let run_id = crate::agent::rescue::scan_shipment(state, id, "MANUAL", true)
        .await
        .map_err(|err| AppError::Internal(err.to_string()))?;
    Ok(Json(json!({
        "shipment_id": id,
        "run_id": run_id,
        "queued": run_id.is_some(),
    })))
}

/// POST /api/agent/scan — manual fleet sweep.
pub async fn scan_all(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<serde_json::Value>, AppError> {
    scan_all_for_tenant(state, user.tenant_id).await
}

pub async fn scan_all_for_tenant(
    state: Arc<AppState>,
    tenant_id: Uuid,
) -> Result<Json<serde_json::Value>, AppError> {
    let ids: Vec<(Uuid,)> = sqlx::query_as(
        r#"SELECT id FROM shipments
           WHERE tenant_id = $1 AND status IN ('PLANNED','IN_TRANSIT','AT_RISK','DIVERTED')
           ORDER BY risk_score DESC, eta ASC LIMIT 20"#,
    )
    .bind(tenant_id)
    .fetch_all(&state.db)
    .await?;
    let mut started = Vec::new();
    for (id,) in ids {
        if let Ok(Some(run_id)) =
            crate::agent::rescue::scan_shipment(state.clone(), id, "MANUAL", true).await
        {
            started.push(json!({"shipment_id": id, "run_id": run_id}));
        }
    }
    Ok(Json(json!({"started": started, "count": started.len()})))
}

/// POST /api/shipments — create a multi-commodity departure directly,
/// issuing Contract v1 and a DP invoice when `status == IN_TRANSIT`.
pub async fn create(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Json(req): Json<CreateShipmentRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    if req.origin_code == req.dest_code {
        return Err(AppError::BadRequest(
            "hub asal dan tujuan tidak boleh sama".into(),
        ));
    }
    if req.manifest.is_empty() {
        return Err(AppError::BadRequest(
            "manifest minimal berisi satu komoditas".into(),
        ));
    }

    let origin: Option<(i16, String, f64, f64, Option<String>)> =
        sqlx::query_as("SELECT id, city, lat, lon, adm4 FROM hubs WHERE code = $1")
            .bind(&req.origin_code)
            .fetch_optional(&state.db)
            .await?;
    let Some((origin_id, origin_city, o_lat, o_lon, _)) = origin else {
        return Err(AppError::BadRequest("hub asal tidak ditemukan".into()));
    };

    let dest: Option<(i16, String, f64, f64, Option<String>)> =
        sqlx::query_as("SELECT id, city, lat, lon, adm4 FROM hubs WHERE code = $1")
            .bind(&req.dest_code)
            .fetch_optional(&state.db)
            .await?;
    let Some((dest_id, dest_city, d_lat, d_lon, dest_adm4)) = dest else {
        return Err(AppError::BadRequest("hub tujuan tidak ditemukan".into()));
    };

    let requested_vehicle = req
        .vehicle
        .as_deref()
        .filter(|v| {
            matches!(
                *v,
                "auto" | "reefer_ship" | "reefer_truck" | "pickup_box" | "multimodal"
            )
        })
        .unwrap_or("auto");
    let vehicle = geo::resolve_leg_kind(
        requested_vehicle,
        &req.origin_code,
        (o_lat, o_lon),
        &req.dest_code,
        (d_lat, d_lon),
    )
    .to_string();

    let status_str = match req.status.as_deref() {
        Some("PLANNED") => "PLANNED",
        _ => "IN_TRANSIT",
    };

    let mut total_qty = Decimal::ZERO;
    let mut expected_rev = Decimal::ZERO;
    let mut lead_commodity_id: Option<i16> = None;
    let mut lead_commodity_name = String::from("Komoditas Pangan");
    let mut lead_qty = Decimal::ZERO;
    let mut manifest_rows = Vec::new();

    for item in &req.manifest {
        if item.qty_kg <= Decimal::ZERO {
            continue;
        }
        let com: Option<(String, Decimal)> =
            sqlx::query_as("SELECT name, reference_price_per_kg FROM commodities WHERE id = $1")
                .bind(item.commodity_id)
                .fetch_optional(&state.db)
                .await?;
        let Some((cname, ref_price)) = com else {
            return Err(AppError::BadRequest(format!(
                "komoditas {} tidak ditemukan",
                item.commodity_id
            )));
        };

        let market_price: Option<(Decimal,)> = sqlx::query_as(
            r#"SELECT price_per_kg FROM regional_market_prices
               WHERE commodity_id = $1 AND hub_id = $2
               ORDER BY price_date DESC, fetched_at DESC LIMIT 1"#,
        )
        .bind(item.commodity_id)
        .bind(dest_id)
        .fetch_optional(&state.db)
        .await?;

        let unit_price = market_price.map(|(p,)| p).unwrap_or(ref_price);
        total_qty += item.qty_kg;
        expected_rev += item.qty_kg * unit_price;
        if item.qty_kg >= lead_qty {
            lead_qty = item.qty_kg;
            lead_commodity_id = Some(item.commodity_id);
            lead_commodity_name = cname.clone();
        }
        manifest_rows.push(json!({
            "commodity_id": item.commodity_id,
            "name": cname,
            "qty_kg": item.qty_kg.to_string(),
            "dest_price_per_kg": unit_price.to_string(),
        }));
    }

    let Some(lead_cid) = lead_commodity_id else {
        return Err(AppError::BadRequest(
            "total berat manifest harus lebih dari 0 kg".into(),
        ));
    };

    let cargo_value = (expected_rev * Decimal::new(72, 2)).round_dp(2);
    let expected_rev = expected_rev.round_dp(2);

    let straight_km = geo::haversine_km((o_lat, o_lon), (d_lat, d_lon));
    let (lane_factor, speed_kmh) = match vehicle.as_str() {
        "reefer_truck" => (1.22, 48.0),
        "pickup_box" => (1.22, 52.0),
        "multimodal" => (1.25, 30.0),
        _ => (1.25, 26.0),
    };
    let duration_h = ((straight_km * lane_factor) / speed_kmh).max(2.0).round() as i64;
    let departed_at = req.departed_at.unwrap_or_else(Utc::now);
    let eta = departed_at + chrono::Duration::hours(duration_h);

    let coords = geo::integrated_waypoints(
        &req.origin_code,
        (o_lat, o_lon),
        &req.dest_code,
        (d_lat, d_lon),
        &vehicle,
    );
    let route_geojson = json!({ "type": "LineString", "coordinates": coords });

    let ref_code = req
        .ref_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "LP-{}-{}",
                Utc::now().format("%Y%m%d-%H%M%S"),
                Uuid::new_v4().simple().to_string()[..4].to_uppercase()
            )
        });

    let duplicate: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM shipments WHERE ref_code = $1")
        .bind(&ref_code)
        .fetch_optional(&state.db)
        .await?;
    if duplicate.is_some() {
        return Err(AppError::Conflict(format!(
            "kode pengiriman {ref_code} sudah tercatat; gunakan kode referensi baru"
        )));
    }

    let manifest_json = serde_json::Value::Array(manifest_rows);

    let id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO shipments
             (ref_code, commodity_id, origin_hub_id, dest_hub_id, qty_kg, cargo_value,
              expected_revenue_idr, departed_at, eta, route_geojson, status, risk_score,
              vehicle_kind, manifest, tenant_id, created_by_user_id)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::shipment_status,25.0,$12,$13,$14,$15)
           RETURNING id"#,
    )
    .bind(&ref_code)
    .bind(lead_cid)
    .bind(origin_id)
    .bind(dest_id)
    .bind(total_qty)
    .bind(cargo_value)
    .bind(expected_rev)
    .bind(departed_at)
    .bind(eta)
    .bind(&route_geojson)
    .bind(status_str)
    .bind(&vehicle)
    .bind(&manifest_json)
    .bind(user.tenant_id)
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;

    if state.config.weather_live {
        let mid_lat = (o_lat + d_lat) / 2.0;
        let mid_lon = (o_lon + d_lon) / 2.0;
        let marine = crate::providers::weather::snapshot(&state, mid_lat, mid_lon).await;
        let warning =
            crate::providers::weather::bmkg_warning(&state, mid_lat, mid_lon, &marine).await;
        let _ = sqlx::query(
            r#"INSERT INTO weather_snapshots
                 (shipment_id, lat, lon, wave_m, wind_kmh, risk_score, source, is_simulated, payload)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)"#,
        )
        .bind(id)
        .bind(mid_lat)
        .bind(mid_lon)
        .bind(Decimal::from_f64_retain(marine.wave_m).unwrap_or_default().round_dp(2))
        .bind(Decimal::from_f64_retain(marine.wind_kmh).unwrap_or_default().round_dp(2))
        .bind(Decimal::from_f64_retain(marine.risk_score).unwrap_or_default().round_dp(2))
        .bind(&marine.source)
        .bind(marine.is_simulated)
        .bind(json!({"warning": warning}))
        .execute(&state.db)
        .await;
    } else if state.config.bmkg_live {
        if let Some(adm4) = dest_adm4 {
            if let Ok(fc) = bmkg::forecast(&state, &adm4).await {
                let first_slot = fc.days.first().and_then(|d| d.slots.first());
                let wind = first_slot.and_then(|s| s.ws).unwrap_or(12.0);
                let tp = first_slot.and_then(|s| s.tp).unwrap_or(0.0);
                let risk = if tp >= 5.0 {
                    55.0
                } else if tp > 0.5 {
                    32.0
                } else {
                    15.0
                };
                let _ = sqlx::query(
                    r#"INSERT INTO weather_snapshots
                         (shipment_id, lat, lon, wave_m, wind_kmh, risk_score, source, is_simulated, payload)
                       VALUES ($1,$2,$3,$4,$5,$6,'BMKG',false,$7)"#,
                )
                .bind(id)
                .bind(d_lat)
                .bind(d_lon)
                .bind(Decimal::from_f64_retain((wind / 15.0).max(0.4)).unwrap_or_default().round_dp(2))
                .bind(Decimal::from_f64_retain(wind).unwrap_or_default().round_dp(2))
                .bind(Decimal::from_f64_retain(risk).unwrap_or_default().round_dp(2))
                .bind(serde_json::to_value(&fc).unwrap_or(serde_json::Value::Null))
                .execute(&state.db)
                .await;
            }
        }
    }

    let mut contract_id: Option<Uuid> = None;
    let mut invoice_link: Option<crate::payments::PaymentLink> = None;

    if status_str == "IN_TRANSIT" {
        let escrow_idr = idr(expected_rev * Decimal::new(5, 3));
        let avg_price = if total_qty > Decimal::ZERO {
            idr(expected_rev / total_qty)
        } else {
            Decimal::ZERO
        };
        let contract_body = draft_contract(&ContractData {
            contract_no: format!("KTR-{ref_code}"),
            version: 1,
            seller_name: user.tenant_name.clone(),
            buyer_name: format!("Pasar Tujuan {dest_city}"),
            commodity_name: lead_commodity_name,
            qty_kg: total_qty,
            price_per_kg: avg_price,
            total_idr: expected_rev,
            escrow_idr,
            origin: origin_city.clone(),
            dest: dest_city.clone(),
            eta: eta.to_rfc3339(),
        });
        let cid: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO contracts(shipment_id, version, buyer_ids, revenue_idr, body_md)
             VALUES($1, 1, $2, $3, $4) RETURNING id",
        )
        .bind(id)
        .bind(Vec::<Uuid>::new())
        .bind(expected_rev)
        .bind(contract_body)
        .fetch_optional(&state.db)
        .await?;
        contract_id = cid;

        let dp_amount = (expected_rev * Decimal::new(30, 2))
            .max(Decimal::from(100_000))
            .round_dp(0);
        if let Ok(link) = crate::payments::create_invoice(
            state.clone(),
            "DP",
            None,
            contract_id,
            Some(id),
            id,
            &ref_code,
            dp_amount,
            dp_amount,
        )
        .await
        {
            invoice_link = Some(link);
        }

        crate::agent::watchdog::register(state.clone(), id, Utc::now()).await;
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "ref_code": ref_code,
            "origin_city": origin_city,
            "dest_city": dest_city,
            "qty_kg": total_qty.to_string(),
            "eta": eta,
            "status": status_str,
            "manifest": manifest_json,
            "contract_id": contract_id,
            "invoice": invoice_link,
        })),
    ))
}

type InvoiceSummaryRow = (String, String, String, Decimal, Option<String>);

fn existing_invoice_json(
    shipment_id: Uuid,
    shipment_status: &str,
    row: InvoiceSummaryRow,
) -> serde_json::Value {
    let (order_id, kind, inv_status, amount_idr, redirect_url) = row;
    let simulated = redirect_url.as_deref().is_some_and(|u| u.starts_with("/?"));
    json!({
        "shipment_id": shipment_id,
        "status": shipment_status,
        "invoice": {
            "order_id": order_id,
            "kind": kind,
            "status": inv_status,
            "amount_idr": amount_idr.to_string(),
            "redirect_url": redirect_url,
            "simulated": simulated,
        }
    })
}

/// POST /api/shipments/:id/arrive — mark a shipment delivered and issue the
/// final settlement Midtrans invoice (`FINAL`) for the remaining balance.
pub async fn arrive(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let row: Option<(Uuid, String, String, Decimal)> = sqlx::query_as(
        "SELECT id, ref_code, status::text, expected_revenue_idr FROM shipments WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(user.tenant_id)
    .fetch_optional(&state.db)
    .await?;
    let Some((shipment_id, ref_code, status, expected_revenue_idr)) = row else {
        return Err(AppError::NotFound);
    };
    if matches!(status.as_str(), "SALVAGED" | "LOST") {
        return Err(AppError::Conflict(format!(
            "pengiriman berstatus {status}, tidak dapat ditandai tiba"
        )));
    }

    if status != "DELIVERED" {
        sqlx::query(
            r#"UPDATE shipments
               SET status = 'DELIVERED', risk_score = 0, next_scan_at = NULL, updated_at = now()
               WHERE id = $1"#,
        )
        .bind(shipment_id)
        .execute(&state.db)
        .await?;
    }

    let existing_final: Option<InvoiceSummaryRow> = sqlx::query_as(
        r#"SELECT order_id, kind, status::text, amount_idr, redirect_url
           FROM transactions
           WHERE shipment_id = $1 AND kind = 'FINAL'
           ORDER BY created_at DESC LIMIT 1"#,
    )
    .bind(shipment_id)
    .fetch_optional(&state.db)
    .await?;

    if let Some(existing) = existing_final {
        return Ok(Json(existing_invoice_json(
            shipment_id,
            "DELIVERED",
            existing,
        )));
    }

    let paid_or_pending: Decimal = sqlx::query_scalar(
        r#"SELECT COALESCE(SUM(DISTINCT_AMT.amount_idr), 0)
           FROM (
             SELECT DISTINCT t.order_id, t.amount_idr
             FROM transactions t
             LEFT JOIN approvals ap ON ap.id = t.approval_id
             LEFT JOIN agent_runs r ON r.id = ap.run_id
             WHERE (t.shipment_id = $1
                    OR r.shipment_id = $1
                    OR (r.allocation_id IS NOT NULL
                        AND r.allocation_id = (SELECT allocation_id FROM shipments WHERE id = $1)))
               AND t.status IN ('PENDING', 'SETTLEMENT')
           ) DISTINCT_AMT"#,
    )
    .bind(shipment_id)
    .fetch_one(&state.db)
    .await?;

    let remaining = (expected_revenue_idr - paid_or_pending).max(Decimal::ZERO);
    let invoice_amount = if remaining > Decimal::ZERO {
        remaining.round_dp(0)
    } else {
        expected_revenue_idr.max(Decimal::ONE).round_dp(0)
    };
    let contract_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contracts WHERE shipment_id = $1 ORDER BY version DESC LIMIT 1",
    )
    .bind(shipment_id)
    .fetch_optional(&state.db)
    .await?;

    let link = crate::payments::create_invoice(
        state,
        "FINAL",
        None,
        contract_id,
        Some(shipment_id),
        shipment_id,
        &ref_code,
        invoice_amount,
        invoice_amount,
    )
    .await?;

    Ok(Json(json!({
        "shipment_id": shipment_id,
        "status": "DELIVERED",
        "invoice": link,
    })))
}

/// POST /api/shipments/:id/invoice — issue a Midtrans DP invoice on demand for
/// shipments created directly via Departure without an allocation approval.
pub async fn create_invoice(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let row: Option<(Uuid, String, String, Decimal)> = sqlx::query_as(
        "SELECT id, ref_code, status::text, expected_revenue_idr FROM shipments WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(user.tenant_id)
    .fetch_optional(&state.db)
    .await?;
    let Some((shipment_id, ref_code, status, expected_revenue_idr)) = row else {
        return Err(AppError::NotFound);
    };

    let existing: Option<InvoiceSummaryRow> = sqlx::query_as(
        r#"SELECT t.order_id, t.kind, t.status::text, t.amount_idr, t.redirect_url
           FROM transactions t
           LEFT JOIN approvals ap ON ap.id = t.approval_id
           LEFT JOIN agent_runs r ON r.id = ap.run_id
           WHERE t.shipment_id = $1
              OR r.shipment_id = $1
              OR (r.allocation_id IS NOT NULL
                  AND r.allocation_id = (SELECT allocation_id FROM shipments WHERE id = $1))
           ORDER BY t.created_at DESC LIMIT 1"#,
    )
    .bind(shipment_id)
    .fetch_optional(&state.db)
    .await?;

    if let Some(existing) = existing {
        return Ok(Json(existing_invoice_json(shipment_id, &status, existing)));
    }

    let dp_amount = (expected_revenue_idr * Decimal::new(30, 2))
        .max(Decimal::from(100_000))
        .round_dp(0);
    let link = crate::payments::create_invoice(
        state,
        "DP",
        None,
        None,
        Some(shipment_id),
        shipment_id,
        &ref_code,
        dp_amount,
        dp_amount,
    )
    .await?;

    Ok(Json(json!({
        "shipment_id": shipment_id,
        "status": status,
        "invoice": link,
    })))
}
