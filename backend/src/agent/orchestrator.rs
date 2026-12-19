use std::sync::Arc;
use std::time::Instant;

use chrono::{Duration as ChronoDuration, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::agent::events::{self, AgentEvent};
use crate::agent::geo;
use crate::agent::state_machine::AgentState;
use crate::domain::allocation::{rank_candidates, BaseInput, CandidateInput};
use crate::domain::buyers::{rank_wholesale_buyers, BuyerInput, BuyerWeights};
use crate::providers::price::resolver::{resolve_prices, ResolvedPrice};
use crate::state::AppState;

const ESCROW_RATE: Decimal = Decimal::from_parts(5, 0, 0, false, 3);

struct Commodity {
    id: i16,
    name: String,
    requires_cold_chain: bool,
    target_temp_c: Decimal,
    ref_temp_c: Decimal,
    shelf_life_ref_h: Decimal,
    q10: Decimal,
    q_full_h: Decimal,
    min_arrival_shelf_h: Decimal,
    max_transit_h: Decimal,
    shrink_rate_per_h: Decimal,
    reference_price_per_kg: Decimal,
    handling_per_kg: Decimal,
}

struct Hub {
    id: i16,
    code: String,
    city: String,
    lat: f64,
    lon: f64,
}

struct Allocation {
    id: Uuid,
    commodity_id: i16,
    origin_hub_id: i16,
    qty_kg: Decimal,
    cost_per_kg: Decimal,
    vehicle_kind: String,
}

async fn emit(
    state: &AppState,
    tx: &broadcast::Sender<AgentEvent>,
    run_id: Uuid,
    event_type: &str,
    payload: serde_json::Value,
) {
    if let Err(err) = events::append(
        &state.db,
        state.redis.as_deref(),
        tx,
        run_id,
        event_type,
        payload,
    )
    .await
    {
        tracing::warn!(%err, "gagal menulis event agen");
    }
}

async fn set_state(db: &PgPool, run_id: Uuid, next: AgentState) {
    let label = state_label(next);
    let _ = sqlx::query("UPDATE agent_runs SET state = $2::agent_state WHERE id = $1")
        .bind(run_id)
        .bind(label)
        .execute(db)
        .await;
}

pub fn state_label(state: AgentState) -> &'static str {
    match state {
        AgentState::Idle => "IDLE",
        AgentState::Monitoring => "MONITORING",
        AgentState::Decomposing => "DECOMPOSING",
        AgentState::ToolCalling => "TOOL_CALLING",
        AgentState::PolicyCheck => "POLICY_CHECK",
        AgentState::AwaitingHumanApproval => "AWAITING_HUMAN_APPROVAL",
        AgentState::ExecutingAction => "EXECUTING_ACTION",
        AgentState::Settled => "SETTLED",
        AgentState::Rejected => "REJECTED",
        AgentState::Expired => "EXPIRED",
        AgentState::Failed => "FAILED",
    }
}

async fn load_allocation(db: &PgPool, run_id: Uuid) -> anyhow::Result<Allocation> {
    let (allocation_id,): (Uuid,) = sqlx::query_as(
        "SELECT allocation_id FROM agent_runs WHERE id = $1 AND allocation_id IS NOT NULL",
    )
    .bind(run_id)
    .fetch_one(db)
    .await?;

    let row: (Uuid, i16, i16, Decimal, Decimal, String) = sqlx::query_as(
        "SELECT id, commodity_id, origin_hub_id, qty_kg, cost_per_kg, vehicle_kind
         FROM allocations WHERE id = $1",
    )
    .bind(allocation_id)
    .fetch_one(db)
    .await?;

    Ok(Allocation {
        id: row.0,
        commodity_id: row.1,
        origin_hub_id: row.2,
        qty_kg: row.3,
        cost_per_kg: row.4,
        vehicle_kind: row.5,
    })
}

async fn load_commodity(db: &PgPool, id: i16) -> anyhow::Result<Commodity> {
    let row = sqlx::query_as::<
        _,
        (
            i16,
            String,
            bool,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
            Decimal,
        ),
    >(
        r#"SELECT id, name, requires_cold_chain, target_temp_c, ref_temp_c, shelf_life_ref_h,
                  q10, q_full_h, min_arrival_shelf_h, max_transit_h, shrink_rate_per_h,
                  reference_price_per_kg
           FROM commodities WHERE id = $1"#,
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    let handling: (Decimal,) =
        sqlx::query_as("SELECT handling_per_kg FROM commodities WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    Ok(Commodity {
        id: row.0,
        name: row.1,
        requires_cold_chain: row.2,
        target_temp_c: row.3,
        ref_temp_c: row.4,
        shelf_life_ref_h: row.5,
        q10: row.6,
        q_full_h: row.7,
        min_arrival_shelf_h: row.8,
        max_transit_h: row.9,
        shrink_rate_per_h: row.10,
        reference_price_per_kg: row.11,
        handling_per_kg: handling.0,
    })
}

async fn load_hubs(db: &PgPool) -> anyhow::Result<std::collections::HashMap<i16, Hub>> {
    let rows: Vec<(i16, String, String, f64, f64)> =
        sqlx::query_as("SELECT id, code, city, lat, lon FROM hubs")
            .fetch_all(db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, code, city, lat, lon)| {
            (
                id,
                Hub {
                    id,
                    code,
                    city,
                    lat,
                    lon,
                },
            )
        })
        .collect())
}

async fn vehicle_cost_per_km(db: &PgPool, vehicle: &str) -> Decimal {
    let kind = match vehicle {
        "pickup_box" => "PICKUP_BOX",
        "reefer_ship" => "KAPAL_REEFER",
        _ => "TRUK_REEFER",
    };
    sqlx::query_scalar::<_, Decimal>(
        "SELECT cost_per_km FROM vehicles WHERE kind = $1 ORDER BY capacity_kg ASC LIMIT 1",
    )
    .bind(kind)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| Decimal::from(4200))
}

async fn sea_lane(db: &PgPool, from: i16, to: i16) -> Option<(Decimal, Decimal, Decimal, Decimal)> {
    sqlx::query_as::<_, (Decimal, Decimal, Decimal, Decimal)>(
        "SELECT distance_nm, duration_h, rate_per_kg_nm, port_fee_idr
         FROM sea_lanes WHERE from_hub_id = $1 AND to_hub_id = $2",
    )
    .bind(from)
    .bind(to)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
}

async fn buyer_capacity(
    db: &PgPool,
    hub_id: i16,
    commodity_id: i16,
    requires_cold: bool,
) -> Decimal {
    sqlx::query_scalar::<_, Decimal>(
        r#"SELECT COALESCE(SUM(bcp.max_qty_kg), 0)
           FROM buyer_commodity_profiles bcp
           JOIN buyers b ON b.id = bcp.buyer_id
           WHERE b.hub_id = $1 AND bcp.commodity_id = $2 AND b.is_active
             AND ($3 = false OR b.has_cold_storage)"#,
    )
    .bind(hub_id)
    .bind(commodity_id)
    .bind(requires_cold)
    .fetch_one(db)
    .await
    .unwrap_or(Decimal::ZERO)
}

struct BuyerRow {
    id: Uuid,
    name: String,
    max_qty_kg: Decimal,
    min_qty_kg: Decimal,
    price_factor: Decimal,
    reliability: Decimal,
    has_cold: bool,
    terms_days: i16,
}

#[allow(clippy::type_complexity)]
async fn load_buyers(db: &PgPool, hub_id: i16, commodity_id: i16) -> Vec<BuyerRow> {
    let rows: Vec<(Uuid, String, Decimal, Decimal, Decimal, Decimal, bool, i16)> = sqlx::query_as(
        r#"SELECT b.id, b.name, bcp.max_qty_kg, bcp.min_qty_kg, bcp.price_factor,
                      b.reliability_score, b.has_cold_storage, bcp.payment_terms_days
               FROM buyers b
               JOIN buyer_commodity_profiles bcp ON bcp.buyer_id = b.id
               WHERE b.hub_id = $1 AND bcp.commodity_id = $2 AND b.is_active
               ORDER BY b.reliability_score DESC, b.id"#,
    )
    .bind(hub_id)
    .bind(commodity_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter()
        .map(
            |(
                id,
                name,
                max_qty_kg,
                min_qty_kg,
                price_factor,
                reliability,
                has_cold,
                terms_days,
            )| {
                BuyerRow {
                    id,
                    name,
                    max_qty_kg,
                    min_qty_kg,
                    price_factor,
                    reliability,
                    has_cold,
                    terms_days,
                }
            },
        )
        .collect()
}

async fn route_for(
    state: &AppState,
    allocation: &Allocation,
    origin: &Hub,
    dest: &Hub,
    vehicle: &str,
    cost_per_km: Decimal,
    lane: Option<(Decimal, Decimal, Decimal, Decimal)>,
) -> (&'static str, geo::Route) {
    let effective_leg = geo::resolve_leg_kind(
        vehicle,
        &origin.code,
        (origin.lat, origin.lon),
        &dest.code,
        (dest.lat, dest.lon),
    );

    if matches!(effective_leg, "reefer_ship" | "multimodal") {
        let route = match lane {
            Some((nm, hours, rate, port)) => {
                geo::sea_route(nm, hours, rate, port, allocation.qty_kg)
            }
            None => geo::fallback_sea_route(
                &origin.code,
                (origin.lat, origin.lon),
                &dest.code,
                (dest.lat, dest.lon),
                allocation.qty_kg,
                cost_per_km,
            ),
        };
        return (effective_leg, route);
    }

    if let Some(base) = state.config.osrm_url.as_deref() {
        if let Ok((km, hours)) =
            geo::osrm_route(base, (origin.lat, origin.lon), (dest.lat, dest.lon)).await
        {
            return (
                effective_leg,
                geo::Route {
                    distance_km: km,
                    duration_h: hours,
                    transport_cost_idr: (km * cost_per_km).round_dp(2),
                    feasible: km > Decimal::ZERO,
                },
            );
        }
    }
    let speed = if effective_leg == "pickup_box" {
        52
    } else {
        48
    };
    (
        effective_leg,
        geo::road_route_speed(
            (origin.lat, origin.lon),
            (dest.lat, dest.lon),
            cost_per_km,
            speed,
        ),
    )
}

fn policy_notes(candidate: &crate::domain::allocation::Candidate) -> serde_json::Value {
    serde_json::Value::Array(
        candidate
            .findings
            .iter()
            .map(|f| {
                json!({
                    "code": format!("{:?}", f.code),
                    "action": format!("{:?}", f.action),
                    "detail": f.detail,
                })
            })
            .collect(),
    )
}

fn route_geojson(origin: &Hub, dest: &Hub, effective_leg: &str) -> serde_json::Value {
    let coords = geo::integrated_waypoints(
        &origin.code,
        (origin.lat, origin.lon),
        &dest.code,
        (dest.lat, dest.lon),
        effective_leg,
    );
    json!({
        "type": "LineString",
        "coordinates": coords,
    })
}

/// Drive one PRE_DISPATCH run from DECOMPOSING to AWAITING_HUMAN_APPROVAL.
/// All arithmetic comes from the Rust domain; the plan is deterministic and
/// audit-logged, so a missing LLM never changes a number.
pub async fn drive_pre_dispatch(
    state: Arc<AppState>,
    tx: broadcast::Sender<AgentEvent>,
    run_id: Uuid,
) -> anyhow::Result<()> {
    match drive_inner(state.clone(), tx.clone(), run_id).await {
        Ok(()) => Ok(()),
        Err(err) => {
            tracing::error!(%err, %run_id, "run PRE_DISPATCH gagal");
            set_state(&state.db, run_id, AgentState::Failed).await;
            let _ = sqlx::query(
                "UPDATE allocations SET status = 'REJECTED'
                 WHERE id = (SELECT allocation_id FROM agent_runs WHERE id = $1)",
            )
            .bind(run_id)
            .execute(&state.db)
            .await;
            emit(
                &state,
                &tx,
                run_id,
                "run.failed",
                json!({"reason": err.to_string()}),
            )
            .await;
            Err(err)
        }
    }
}

async fn drive_inner(
    state: Arc<AppState>,
    tx: broadcast::Sender<AgentEvent>,
    run_id: Uuid,
) -> anyhow::Result<()> {
    let db = &state.db;
    let allocation = load_allocation(db, run_id).await?;
    let commodity = load_commodity(db, allocation.commodity_id).await?;
    let hubs = load_hubs(db).await?;
    let origin = hubs
        .get(&allocation.origin_hub_id)
        .ok_or_else(|| anyhow::anyhow!("hub asal tidak ditemukan"))?;

    set_state(db, run_id, AgentState::Decomposing).await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "DECOMPOSING", "mode": "PRE_DISPATCH"}),
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "plan.ready",
        json!({
            "source": "FALLBACK",
            "rationale": format!(
                "Pilih kota tujuan dengan margin bersih tertinggi untuk {} dari {}.",
                commodity.name, origin.city
            )
        }),
    )
    .await;

    // T1 — prices from the ordered provider chain.
    let started = Instant::now();
    emit(&state, &tx, run_id, "tool.started", json!({"tool": "T1"})).await;
    let prices: Vec<ResolvedPrice> =
        resolve_prices(db, state.redis.as_deref(), commodity.id, Some(&origin.code)).await?;
    let price_age_hours = prices
        .iter()
        .map(|p| p.age_seconds)
        .max()
        .unwrap_or(0)
        .max(0);
    log_tool(
        db,
        run_id,
        "fetch_regional_commodity_prices",
        json!({"commodity_id": commodity.id, "hub_codes": prices.iter().map(|p| p.hub_code.clone()).collect::<Vec<_>>()}),
        json!({"rows": prices.len(), "providers": prices.iter().map(|p| p.provider_kind.label()).collect::<Vec<_>>()}),
        "OK",
        started.elapsed().as_millis() as i32,
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "tool.finished",
        json!({"tool": "T1", "status": "OK", "rows": prices.len()}),
    )
    .await;

    set_state(db, run_id, AgentState::ToolCalling).await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "TOOL_CALLING"}),
    )
    .await;

    let cost_per_km = vehicle_cost_per_km(db, &allocation.vehicle_kind).await;
    let mut inputs = Vec::new();
    let mut skipped = 0usize;

    for price in &prices {
        let Some(dest) = hubs.get(&price.hub_id) else {
            continue;
        };
        let lane = sea_lane(db, allocation.origin_hub_id, dest.id).await;
        let (_leg_kind, route) = route_for(
            &state,
            &allocation,
            origin,
            dest,
            &allocation.vehicle_kind,
            cost_per_km,
            lane,
        )
        .await;
        if !route.feasible {
            skipped += 1;
            continue;
        }
        let capacity =
            buyer_capacity(db, dest.id, commodity.id, commodity.requires_cold_chain).await;
        let deviation = if commodity.reference_price_per_kg > Decimal::ZERO {
            ((price.price_per_kg - commodity.reference_price_per_kg)
                / commodity.reference_price_per_kg
                * Decimal::from(100))
            .round_dp(2)
        } else {
            Decimal::ZERO
        };
        inputs.push(CandidateInput {
            hub_code: dest.code.clone(),
            city: dest.city.clone(),
            price_per_kg: price.price_per_kg,
            price_deviation_pct: Some(deviation),
            transport_cost_idr: route.transport_cost_idr,
            handling_cost_idr: (commodity.handling_per_kg * allocation.qty_kg).round_dp(2),
            shrink_rate_per_h: commodity.shrink_rate_per_h,
            shelf_life_ref_h: commodity.shelf_life_ref_h,
            q10: commodity.q10,
            ref_temp_c: commodity.ref_temp_c,
            transit_temp_c: commodity.target_temp_c + Decimal::from(2),
            quality_full_h: commodity.q_full_h,
            duration_h: Some(route.duration_h),
            buyer_sellable_kg: capacity,
            distance_km: route.distance_km,
        });
    }

    // T2 — distance matrix is fully derived above; log it as evidence.
    let started = Instant::now();
    log_tool(
        db,
        run_id,
        "get_distance_matrix",
        json!({"origin_hub_code": origin.code, "vehicle": allocation.vehicle_kind}),
        json!({"routes": inputs.len(), "skipped": skipped, "fallback": "great-circle x1.3"}),
        "OK",
        started.elapsed().as_millis() as i32,
    )
    .await;

    let base = BaseInput {
        qty_departed_kg: allocation.qty_kg,
        cost_per_kg: allocation.cost_per_kg,
        escrow_fee_rate: ESCROW_RATE,
        min_arrival_shelf_h: commodity.min_arrival_shelf_h,
        max_transit_h: Some(commodity.max_transit_h),
        price_age_hours: Decimal::from(price_age_hours) / Decimal::from(3600),
    };
    let ranked = rank_candidates(&base, &inputs);

    // T3 — margin evidence and candidate persistence.
    let started = Instant::now();
    sqlx::query("DELETE FROM allocation_candidates WHERE allocation_id = $1")
        .bind(allocation.id)
        .execute(db)
        .await?;

    let mut top_ids: Vec<Uuid> = Vec::new();
    for candidate in &ranked.candidates {
        let dest = hubs
            .values()
            .find(|h| h.code == candidate.hub_code)
            .ok_or_else(|| anyhow::anyhow!("hub tujuan hilang"))?;
        let source = prices
            .iter()
            .find(|p| p.hub_code == candidate.hub_code)
            .map(|p| p.source.as_str())
            .unwrap_or("SYNTHETIC_REF");
        let price_row = prices.iter().find(|p| p.hub_code == candidate.hub_code);
        let age = price_row
            .map(|p| p.age_seconds)
            .unwrap_or(0)
            .min(i32::MAX as i64) as i32;
        let (effective_leg, route) = route_for(
            &state,
            &allocation,
            origin,
            dest,
            &allocation.vehicle_kind,
            cost_per_km,
            sea_lane(db, allocation.origin_hub_id, dest.id).await,
        )
        .await;
        let dp = (candidate.margin.net_margin_idr * Decimal::new(30, 2)).max(Decimal::ZERO);
        let candidate_id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO allocation_candidates
                 (allocation_id, run_id, dest_hub_id, leg_kind, price_per_kg, price_source,
                  price_age_s, distance_km, duration_h, qty_arrive_kg, shrinkage_kg,
                  shrinkage_cost_idr, remaining_hours_on_arrival, quality_factor,
                  revenue_idr, cogs_idr, transport_cost_idr, handling_cost_idr,
                  escrow_fee_idr, net_margin_idr, margin_pct, unsold_kg, dp_amount,
                  rank, policy_passed, policy_notes, route_geojson)
               VALUES ($1,$2,$3,$4,$5,$6::price_source,$7,$8,$9,$10,$11,$12,$13,$14,
                       $15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27)
               RETURNING id"#,
        )
        .bind(allocation.id)
        .bind(run_id)
        .bind(dest.id)
        .bind(effective_leg)
        .bind(price_row.map(|p| p.price_per_kg).unwrap_or(Decimal::ZERO))
        .bind(source)
        .bind(age)
        .bind(candidate.distance_km)
        .bind(candidate.duration_h)
        .bind(candidate.qty_arrive_kg)
        .bind(allocation.qty_kg - candidate.qty_arrive_kg)
        .bind(candidate.margin.shrinkage_cost_idr)
        .bind(candidate.arrival_shelf_h)
        .bind(candidate.quality_factor)
        .bind(candidate.margin.revenue_idr)
        .bind(candidate.margin.cogs_idr)
        .bind(route.transport_cost_idr)
        .bind((commodity.handling_per_kg * allocation.qty_kg).round_dp(2))
        .bind(candidate.margin.escrow_fee_idr)
        .bind(candidate.margin.net_margin_idr)
        .bind(candidate.margin.margin_pct)
        .bind(allocation.qty_kg - candidate.sellable_kg)
        .bind(dp)
        .bind(candidate.rank.map(|r| r as i16))
        .bind(candidate.feasible)
        .bind(policy_notes(candidate))
        .bind(route_geojson(origin, dest, effective_leg))
        .fetch_one(db)
        .await?;

        if matches!(candidate.rank, Some(rank) if rank <= 3) {
            top_ids.push(candidate_id);
            persist_buyers(
                db,
                candidate_id,
                dest.id,
                commodity.id,
                candidate.sellable_kg,
            )
            .await?;
        }
    }

    log_tool(
        db,
        run_id,
        "calculate_net_arbitrage_margin",
        json!({"allocation_id": allocation.id, "candidates": ranked.candidates.len()}),
        json!({"top": ranked.top.iter().map(|c| json!({
            "hub_code": c.hub_code,
            "net_margin_idr": c.margin.net_margin_idr,
            "rank": c.rank,
        })).collect::<Vec<_>>()}),
        "OK",
        started.elapsed().as_millis() as i32,
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "tool.finished",
        json!({
            "tool": "T3",
            "status": "OK",
            "candidates": ranked.candidates.len(),
            "feasible": ranked.top.len(),
        }),
    )
    .await;

    set_state(db, run_id, AgentState::PolicyCheck).await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "POLICY_CHECK", "findings": ranked.candidates.iter().filter(|c| !c.feasible).count()}),
    )
    .await;

    if ranked.top.is_empty() || top_ids.is_empty() {
        anyhow::bail!("tidak ada kandidat yang lolos guardrail");
    }

    let claimed_by = origin.city.clone();
    let approval_price = sqlx::query_scalar::<_, Decimal>(
        "SELECT price_per_kg FROM allocation_candidates WHERE id=$1",
    )
    .bind(top_ids[0])
    .fetch_one(db)
    .await?;
    let approval_id = Uuid::new_v4();
    let expires = Utc::now() + ChronoDuration::minutes(30);
    let claims = crate::agent::approval_token::ApprovalClaims {
        approval_id: approval_id.to_string(),
        run_id: run_id.to_string(),
        kind: crate::agent::approval_token::ApprovalKind::Allocation,
        exp_unix: expires.timestamp(),
        jti: Uuid::new_v4().to_string(),
    };
    let token =
        crate::agent::approval_token::issue_token(state.config.app_secret.as_bytes(), &claims)
            .map_err(|_| anyhow::anyhow!("gagal membuat token persetujuan"))?;
    let hash = crate::agent::approval_token::token_hash(&token);

    sqlx::query(
        r#"INSERT INTO approvals
             (id, run_id, kind, candidate_id, status, channel, token_hash, expires_at,
              adjust_payload)
           VALUES ($1,$2,'ALLOCATION',$3,'PENDING','WEB',$4,$5,$6)"#,
    )
    .bind(approval_id)
    .bind(run_id)
    .bind(top_ids[0])
    .bind(hash)
    .bind(expires)
    .bind(json!({
        "candidate_id": top_ids[0],
        "price_per_kg": approval_price.to_string(),
        "risk_score": 0,
        "captured_at": Utc::now(),
    }))
    .execute(db)
    .await?;

    sqlx::query("UPDATE allocations SET status = 'AWAITING_APPROVAL' WHERE id = $1")
        .bind(allocation.id)
        .execute(db)
        .await?;

    set_state(db, run_id, AgentState::AwaitingHumanApproval).await;
    emit(
        &state,
        &tx,
        run_id,
        "approval.requested",
        json!({
            "approval_id": approval_id,
            "kind": "ALLOCATION",
            "candidate_id": top_ids[0],
            "candidate_city": ranked.top[0].city,
            "net_margin_idr": ranked.top[0].margin.net_margin_idr.to_string(),
            "expires_at": expires,
            "claimed_by": claimed_by,
        }),
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "AWAITING_HUMAN_APPROVAL"}),
    )
    .await;

    Ok(())
}

async fn persist_buyers(
    db: &PgPool,
    candidate_id: Uuid,
    hub_id: i16,
    commodity_id: i16,
    sellable_kg: Decimal,
) -> anyhow::Result<()> {
    let rows = load_buyers(db, hub_id, commodity_id).await;
    let inputs: Vec<BuyerInput> = rows
        .iter()
        .map(|b| {
            let terms_fit =
                (Decimal::ONE - Decimal::from(b.terms_days) / Decimal::from(30)).max(Decimal::ZERO);
            BuyerInput {
                buyer_id: b.id.to_string(),
                name: b.name.clone(),
                hub_code: hub_id.to_string(),
                accepts_commodity_class: true,
                has_cold_storage: b.has_cold,
                is_active: true,
                min_qty_kg: b.min_qty_kg,
                max_qty_kg: b.max_qty_kg,
                price_factor: b.price_factor,
                reliability: b.reliability,
                cold_storage_fit: if b.has_cold {
                    Decimal::new(9, 1)
                } else {
                    Decimal::new(4, 1)
                },
                terms_fit,
            }
        })
        .collect();
    let ranked = rank_wholesale_buyers(sellable_kg, true, &inputs, BuyerWeights::default(), 8);
    for buyer in ranked.buyers {
        let Ok(buyer_id) = Uuid::parse_str(&buyer.buyer_id) else {
            continue;
        };
        sqlx::query(
            r#"INSERT INTO candidate_buyer_allocations
                 (candidate_id, buyer_id, alloc_kg, unit_price, match_score)
               VALUES ($1,$2,$3,$4,$5)
               ON CONFLICT (candidate_id, buyer_id) DO UPDATE
                 SET alloc_kg = EXCLUDED.alloc_kg, match_score = EXCLUDED.match_score"#,
        )
        .bind(candidate_id)
        .bind(buyer_id)
        .bind(buyer.alloc_kg)
        .bind(Decimal::ZERO)
        .bind(buyer.match_score)
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn log_tool(
    db: &PgPool,
    run_id: Uuid,
    tool_name: &str,
    args: serde_json::Value,
    result: serde_json::Value,
    status: &str,
    duration_ms: i32,
) {
    let _ = sqlx::query(
        r#"INSERT INTO tool_calls (run_id, tool_name, args, result, status, duration_ms)
           VALUES ($1,$2,$3,$4,$5,$6)"#,
    )
    .bind(run_id)
    .bind(tool_name)
    .bind(args)
    .bind(result)
    .bind(status)
    .bind(duration_ms)
    .execute(db)
    .await;
}

/// Re-enqueue runs that were interrupted by a restart. Terminal runs and runs
/// waiting for a human are left alone.
pub async fn recover_runs(db: &PgPool) -> anyhow::Result<Vec<Uuid>> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(
        r#"SELECT id FROM agent_runs
           WHERE arbitrage_mode = 'PRE_DISPATCH'
             AND state IN ('DECOMPOSING','TOOL_CALLING','POLICY_CHECK')
           ORDER BY started_at"#,
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_dispatch_path_is_legal() {
        use crate::agent::state_machine::AgentState;
        use crate::agent::ArbitrageMode;
        let path = [
            AgentState::Idle,
            AgentState::Decomposing,
            AgentState::ToolCalling,
            AgentState::PolicyCheck,
            AgentState::AwaitingHumanApproval,
        ];
        for pair in path.windows(2) {
            assert!(pair[0].can_transition(pair[1], ArbitrageMode::PreDispatch));
        }
    }

    #[test]
    fn state_labels_match_sql_enum() {
        assert_eq!(
            state_label(AgentState::AwaitingHumanApproval),
            "AWAITING_HUMAN_APPROVAL"
        );
    }
}
