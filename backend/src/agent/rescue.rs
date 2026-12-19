use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::agent::events::{self, AgentEvent};
use crate::agent::geo;
use crate::agent::state_machine::AgentState;
use crate::domain::money::idr;
use crate::domain::options::{simulate_options, OptionInput, OptionKind};
use crate::domain::shelf_life;
use crate::providers::price::resolver::resolve_prices;
use crate::providers::weather;
use crate::state::AppState;

const ESCROW_RATE: Decimal = Decimal::from_parts(5, 0, 0, false, 3);

#[derive(Debug, sqlx::FromRow)]
struct ShipmentRow {
    commodity_id: i16,
    origin_hub_id: i16,
    dest_hub_id: i16,
    qty_kg: Decimal,
    expected_revenue_idr: Decimal,
    departed_at: DateTime<Utc>,
    eta: DateTime<Utc>,
    route_geojson: Value,
    status: String,
}

#[derive(Debug, sqlx::FromRow)]
struct CommodityRow {
    id: i16,
    name: String,
    target_temp_c: Decimal,
    ref_temp_c: Decimal,
    shelf_life_ref_h: Decimal,
    q10: Decimal,
    q_full_h: Decimal,
    critical_threshold_h: Decimal,
    reference_price_per_kg: Decimal,
    handling_per_kg: Decimal,
    requires_cold_chain: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct HubRow {
    id: i16,
    code: String,
    city: String,
    lat: f64,
    lon: f64,
}

#[derive(Debug, sqlx::FromRow)]
struct SpotBuyer {
    id: Uuid,
    name: String,
    price_factor: Decimal,
    has_cold_storage: bool,
}

async fn emit(
    state: &AppState,
    tx: &broadcast::Sender<AgentEvent>,
    run_id: Uuid,
    event_type: &str,
    payload: Value,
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
        tracing::warn!(%err, "gagal menulis event rescue");
    }
}

async fn set_state(db: &PgPool, run_id: Uuid, state: AgentState) {
    let label = match state {
        AgentState::Decomposing => "DECOMPOSING",
        AgentState::ToolCalling => "TOOL_CALLING",
        AgentState::PolicyCheck => "POLICY_CHECK",
        AgentState::AwaitingHumanApproval => "AWAITING_HUMAN_APPROVAL",
        AgentState::Failed => "FAILED",
        _ => "IDLE",
    };
    let _ = sqlx::query("UPDATE agent_runs SET state = $2::agent_state WHERE id = $1")
        .bind(run_id)
        .bind(label)
        .execute(db)
        .await;
}

async fn log_tool(
    db: &PgPool,
    run_id: Uuid,
    name: &str,
    args: Value,
    result: Value,
    status: &str,
    duration_ms: i32,
) {
    let _ = sqlx::query(
        r#"INSERT INTO tool_calls (run_id, tool_name, args, result, status, duration_ms)
           VALUES ($1,$2,$3,$4,$5,$6)"#,
    )
    .bind(run_id)
    .bind(name)
    .bind(args)
    .bind(result)
    .bind(status)
    .bind(duration_ms)
    .execute(db)
    .await;
}

async fn load_shipment(db: &PgPool, id: Uuid) -> anyhow::Result<ShipmentRow> {
    Ok(sqlx::query_as::<_, ShipmentRow>(
        r#"SELECT commodity_id, origin_hub_id, dest_hub_id, qty_kg,
                  expected_revenue_idr, departed_at, eta, route_geojson, status::text
           FROM shipments WHERE id = $1"#,
    )
    .bind(id)
    .fetch_one(db)
    .await?)
}

async fn load_commodity(db: &PgPool, id: i16) -> anyhow::Result<CommodityRow> {
    Ok(sqlx::query_as::<_, CommodityRow>(
        r#"SELECT id, name, target_temp_c, ref_temp_c, shelf_life_ref_h, q10, q_full_h,
                  critical_threshold_h, reference_price_per_kg, handling_per_kg, requires_cold_chain
           FROM commodities WHERE id = $1"#,
    )
    .bind(id)
    .fetch_one(db)
    .await?)
}

async fn load_hubs(db: &PgPool) -> anyhow::Result<HashMap<i16, HubRow>> {
    let rows = sqlx::query_as::<_, HubRow>(
        "SELECT id, code, city, lat, lon FROM hubs WHERE is_market AND is_active",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|h| (h.id, h)).collect())
}

async fn hub_closed(state: &AppState, code: &str) -> bool {
    use fred::interfaces::KeysInterface;
    let Some(redis) = state.redis.as_deref() else {
        return false;
    };
    redis
        .get::<Option<String>, _>(format!("demo:hub_closed:{code}"))
        .await
        .ok()
        .flatten()
        .is_some()
}

fn risk_from_weather(weather: &weather::Weather) -> f64 {
    weather.risk_score.clamp(0.0, 100.0)
}

async fn quick_risk(state: &AppState, shipment: &ShipmentRow, hub: &HubRow) -> f64 {
    let weather = weather::snapshot(state, hub.lat, hub.lon).await;
    let quake_boost = crate::providers::bmkg::quake_hazard_for_point(state, hub.lat, hub.lon)
        .await
        .map(|(b, _, _)| b)
        .unwrap_or(0.0);
    let elapsed_h = (Utc::now() - shipment.departed_at).num_minutes().max(0) as f64 / 60.0;
    let eta_h = (shipment.eta - shipment.departed_at).num_minutes().max(0) as f64 / 60.0;
    let late = (elapsed_h - eta_h).max(0.0);
    (risk_from_weather(&weather) + quake_boost + late * 2.0).min(100.0)
}

/// Create (or reuse) a Mode 2 run for a shipment. `force` is true for the
/// manual "Pindai Sekarang" button; the watchdog respects the risk gate so it
/// does not burn runs on every calm shipment.
pub async fn scan_shipment(
    state: Arc<AppState>,
    shipment_id: Uuid,
    trigger: &str,
    force: bool,
) -> anyhow::Result<Option<Uuid>> {
    let shipment = load_shipment(&state.db, shipment_id).await?;
    if matches!(shipment.status.as_str(), "DELIVERED" | "SALVAGED" | "LOST") {
        return Ok(None);
    }
    let hubs = load_hubs(&state.db).await?;
    let hub = hubs
        .get(&shipment.dest_hub_id)
        .or_else(|| hubs.get(&shipment.origin_hub_id))
        .ok_or_else(|| anyhow::anyhow!("hub shipment tidak ditemukan"))?;
    let risk = quick_risk(&state, &shipment, hub).await;
    if !force && risk < 30.0 {
        let due = Utc::now() + crate::agent::watchdog::interval_for_risk(risk);
        sqlx::query("UPDATE shipments SET next_scan_at = $2, risk_score = $3 WHERE id = $1")
            .bind(shipment_id)
            .bind(due)
            .bind(
                Decimal::from_f64_retain(risk)
                    .unwrap_or_default()
                    .round_dp(2),
            )
            .execute(&state.db)
            .await?;
        return Ok(None);
    }

    let existing: Option<(Uuid,)> = sqlx::query_as(
        r#"SELECT id FROM agent_runs
           WHERE shipment_id = $1 AND arbitrage_mode = 'IN_TRANSIT_RESCUE'
             AND state NOT IN ('SETTLED','REJECTED','EXPIRED','FAILED','IDLE')
           ORDER BY started_at DESC LIMIT 1"#,
    )
    .bind(shipment_id)
    .fetch_optional(&state.db)
    .await?;
    if let Some((run_id,)) = existing {
        return Ok(Some(run_id));
    }

    let both = ["SCHEDULED", "MANUAL", "INJECTOR", "USER_INPUT"];
    let trigger = if both.contains(&trigger) {
        trigger
    } else {
        "USER_INPUT"
    };
    let run_id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO agent_runs (arbitrage_mode, shipment_id, trigger, state)
           VALUES ('IN_TRANSIT_RESCUE',$1,$2,'DECOMPOSING') RETURNING id"#,
    )
    .bind(shipment_id)
    .bind(trigger)
    .fetch_one(&state.db)
    .await?;
    sqlx::query("UPDATE shipments SET status = 'AT_RISK', risk_score = $2, next_scan_at = now() + INTERVAL '5 minutes' WHERE id = $1 AND status <> 'SALVAGED'")
        .bind(shipment_id)
        .bind(Decimal::from_f64_retain(risk).unwrap_or_default().round_dp(2))
        .execute(&state.db)
        .await?;

    let state_bg = state.clone();
    let tx = state.events.clone();
    tokio::spawn(async move {
        if let Err(err) = drive_in_transit_rescue(state_bg, tx, run_id, shipment_id).await {
            tracing::warn!(%err, %run_id, "rescue run gagal");
        }
    });
    Ok(Some(run_id))
}

/// Drive T5–T10 for an in-transit shipment and stop at HITL.
pub async fn drive_in_transit_rescue(
    state: Arc<AppState>,
    tx: broadcast::Sender<AgentEvent>,
    run_id: Uuid,
    shipment_id: Uuid,
) -> anyhow::Result<()> {
    match drive_inner(state.clone(), tx.clone(), run_id, shipment_id).await {
        Ok(()) => Ok(()),
        Err(err) => {
            tracing::error!(%err, %run_id, "run rescue gagal");
            set_state(&state.db, run_id, AgentState::Failed).await;
            let _ = sqlx::query("UPDATE agent_runs SET finished_at = now() WHERE id = $1")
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
    shipment_id: Uuid,
) -> anyhow::Result<()> {
    let db = &state.db;
    let shipment = load_shipment(db, shipment_id).await?;
    let commodity = load_commodity(db, shipment.commodity_id).await?;
    let hubs = load_hubs(db).await?;
    let origin = hubs
        .get(&shipment.origin_hub_id)
        .ok_or_else(|| anyhow::anyhow!("hub asal hilang"))?;
    let dest = hubs
        .get(&shipment.dest_hub_id)
        .ok_or_else(|| anyhow::anyhow!("hub tujuan hilang"))?;

    set_state(db, run_id, AgentState::Decomposing).await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "DECOMPOSING", "mode": "IN_TRANSIT_RESCUE"}),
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
                "Nilai opsi salvage {} menuju {} dibandingkan dengan membiarkan muatan berjalan.",
                commodity.name, dest.city
            )
        }),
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

    // T5 weather at the current position (or midpoint when seed has no GPS).
    let started = std::time::Instant::now();
    emit(&state, &tx, run_id, "tool.started", json!({"tool": "T5"})).await;
    let (cur_lat, cur_lon): (Option<f64>, Option<f64>) =
        sqlx::query_as("SELECT cur_lat, cur_lon FROM shipments WHERE id=$1")
            .bind(shipment_id)
            .fetch_one(db)
            .await?;
    let lat = cur_lat.unwrap_or_else(|| (origin.lat + dest.lat) / 2.0);
    let lon = cur_lon.unwrap_or_else(|| (origin.lon + dest.lon) / 2.0);
    let weather = weather::snapshot(&state, lat, lon).await;
    let mut warning = weather::bmkg_warning(&state, lat, lon, &weather).await;
    let quake = crate::providers::bmkg::quake_hazard_for_point(&state, lat, lon).await;
    let quake_boost = quake.as_ref().map(|(b, _, _)| *b).unwrap_or(0.0);
    if let Some((_, qtext, _)) = &quake {
        if quake_boost >= 35.0 {
            warning.level = "AWAS".into();
        } else if warning.level == "AMAN" {
            warning.level = "WASPADA".into();
        }
        warning.text = format!("{} | {qtext}", warning.text);
    }
    let risk_score = (risk_from_weather(&weather) + quake_boost).min(100.0);
    sqlx::query("UPDATE shipments SET risk_score = $2 WHERE id = $1")
        .bind(shipment_id)
        .bind(
            Decimal::from_f64_retain(risk_score)
                .unwrap_or_default()
                .round_dp(2),
        )
        .execute(db)
        .await
        .ok();
    sqlx::query(
        r#"INSERT INTO weather_snapshots
             (shipment_id, lat, lon, wave_m, wind_kmh, risk_score, source, is_simulated, payload)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)"#,
    )
    .bind(shipment_id)
    .bind(lat)
    .bind(lon)
    .bind(Decimal::from_f64_retain(weather.wave_m).unwrap_or_default())
    .bind(Decimal::from_f64_retain(weather.wind_kmh).unwrap_or_default())
    .bind(
        Decimal::from_f64_retain(risk_score)
            .unwrap_or_default()
            .round_dp(2),
    )
    .bind(&weather.source)
    .bind(weather.is_simulated)
    .bind(json!({
        "warning": warning,
        "quake": quake.as_ref().map(|(_, text, q)| json!({
            "text": text,
            "magnitude": q.gempa.magnitude,
            "wilayah": q.gempa.wilayah,
            "potensi": q.gempa.potensi,
        })),
    }))
    .execute(db)
    .await
    .ok();
    log_tool(
        db,
        run_id,
        "get_marine_weather",
        json!({"shipment_id": shipment_id, "lat": lat, "lon": lon}),
        json!({
            "wave_m": weather.wave_m,
            "wind_kmh": weather.wind_kmh,
            "source": weather.source,
            "simulated": weather.is_simulated,
        }),
        "OK",
        started.elapsed().as_millis() as i32,
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "tool.finished",
        json!({"tool": "T5", "status": "OK", "source": weather.source, "wave_m": weather.wave_m}),
    )
    .await;
    emit(&state, &tx, run_id, "tool.started", json!({"tool": "T6"})).await;
    log_tool(
        db,
        run_id,
        "get_bmkg_warning",
        json!({"lat": lat, "lon": lon}),
        json!({"level": warning.level, "text": warning.text, "source": warning.source}),
        "OK",
        1,
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "warning.issued",
        json!({"tool": "T6", "level": warning.level, "text": warning.text, "source": warning.source}),
    )
    .await;

    // T7 shelf life, with storm heat as an extra transit-temperature penalty.
    emit(&state, &tx, run_id, "tool.started", json!({"tool": "T7"})).await;
    let elapsed_h_decimal =
        Decimal::from((Utc::now() - shipment.departed_at).num_minutes().max(0)) / Decimal::from(60);
    let eta_h_decimal = Decimal::from((shipment.eta - shipment.departed_at).num_minutes().max(0))
        / Decimal::from(60);
    let transit_temp = commodity.target_temp_c
        + Decimal::from(2)
        + Decimal::from_f64_retain(weather.risk_score / 45.0)
            .unwrap_or_default()
            .round_dp(1);
    let current = shelf_life::compute_shelf_life(
        commodity.shelf_life_ref_h,
        commodity.q10,
        commodity.ref_temp_c,
        &[shelf_life::TempSegment {
            duration_h: elapsed_h_decimal,
            temp_c: transit_temp,
        }],
        &[shelf_life::TempSegment {
            duration_h: eta_h_decimal,
            temp_c: transit_temp,
        }],
        commodity.q_full_h,
        commodity.critical_threshold_h,
    );

    let prices =
        resolve_prices(db, state.redis.as_deref(), commodity.id, Some(&origin.code)).await?;
    let price_for = |hub_id: i16| {
        prices
            .iter()
            .find(|p| p.hub_id == hub_id)
            .map(|p| (p.price_per_kg, p.source.as_str().to_string()))
    };

    let route_price = price_for(dest.id)
        .map(|p| p.0)
        .unwrap_or(commodity.reference_price_per_kg);
    let keep_qf = current.quality_factor_on_eta;
    let eta_shelf_now = current.remaining_hours_on_eta;

    // T8 alternatives: nearest open hubs plus the current destination.
    let mut alternatives: Vec<HubRow> = hubs
        .values()
        .filter(|h| h.id != origin.id && h.id != dest.id)
        .cloned()
        .collect();
    alternatives.sort_by(|a, b| {
        let da = geo::haversine_km((dest.lat, dest.lon), (a.lat, a.lon));
        let db_ = geo::haversine_km((dest.lat, dest.lon), (b.lat, b.lon));
        da.partial_cmp(&db_).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut alt_options = Vec::new();
    for hub in alternatives.iter().take(6) {
        if hub_closed(&state, &hub.code).await {
            continue;
        }
        if let Some((price, _)) = price_for(hub.id) {
            let (km, duration) = if let Some(base) = state.config.osrm_url.as_deref() {
                match geo::osrm_route(base, (origin.lat, origin.lon), (hub.lat, hub.lon)).await {
                    Ok((km, duration)) => (km, duration),
                    Err(_) => {
                        let km =
                            geo::haversine_km((origin.lat, origin.lon), (hub.lat, hub.lon)) * 1.3;
                        (
                            Decimal::from_f64_retain(km).unwrap_or_default().round_dp(2),
                            Decimal::from_f64_retain(km / 45.0)
                                .unwrap_or_default()
                                .round_dp(2),
                        )
                    }
                }
            } else {
                let km = geo::haversine_km((origin.lat, origin.lon), (hub.lat, hub.lon)) * 1.3;
                (
                    Decimal::from_f64_retain(km).unwrap_or_default().round_dp(2),
                    Decimal::from_f64_retain(km / 45.0)
                        .unwrap_or_default()
                        .round_dp(2),
                )
            };
            alt_options.push((hub.clone(), price, km, duration));
            if alt_options.len() >= 2 {
                break;
            }
        }
    }
    log_tool(
        db,
        run_id,
        "get_alternative_route",
        json!({"shipment_id": shipment_id, "mode": "road/sea fallback"}),
        json!({"alternatives": alt_options.iter().map(|(h, _, km, _)| json!({
            "hub_code": h.code, "city": h.city, "distance_km": km.round()
        })).collect::<Vec<_>>()}),
        "OK",
        2,
    )
    .await;

    // T9 spot buyers near the current position.
    let spot_hubs: Vec<&HubRow> = hubs
        .values()
        .filter(|h| {
            let km = geo::haversine_km((lat, lon), (h.lat, h.lon));
            km < 1200.0
        })
        .collect();
    let mut spot: Option<(SpotBuyer, HubRow, Decimal)> = None;
    for hub in spot_hubs {
        let rows = sqlx::query_as::<_, SpotBuyer>(
            r#"SELECT b.id, b.name, bcp.price_factor, b.has_cold_storage
               FROM buyers b
               JOIN buyer_commodity_profiles bcp ON bcp.buyer_id = b.id
               WHERE b.hub_id = $1 AND bcp.commodity_id = $2 AND b.is_active AND b.is_spot_buyer
                 AND ($3 = false OR b.has_cold_storage)
               ORDER BY b.reliability_score DESC LIMIT 1"#,
        )
        .bind(hub.id)
        .bind(commodity.id)
        .bind(commodity.requires_cold_chain)
        .fetch_optional(db)
        .await
        .unwrap_or(None);
        if let Some(buyer) = rows {
            let price = commodity.reference_price_per_kg * buyer.price_factor;
            spot = Some((buyer, hub.clone(), price));
            break;
        }
    }
    log_tool(
        db,
        run_id,
        "find_spot_buyers",
        json!({"shipment_id": shipment_id, "lat": lat, "lon": lon}),
        json!({"buyer": spot.as_ref().map(|(b, h, p)| json!({
            "name": b.name, "hub_code": h.code, "price_per_kg": p.round_dp(2)
        }))}),
        "OK",
        3,
    )
    .await;

    type OptionMetaEntry = (OptionKind, Value, Option<Uuid>, Decimal, Option<i16>);
    let mut inputs: Vec<OptionInput> = Vec::new();
    let mut meta: HashMap<String, OptionMetaEntry> = HashMap::new();
    let mut push = |id: &str,
                    kind: OptionKind,
                    qty: Decimal,
                    price: Decimal,
                    qf: Decimal,
                    transport: Decimal,
                    handling: Decimal,
                    hours: Decimal,
                    feasible: bool,
                    route: Value,
                    buyer: Option<Uuid>,
                    discount: Decimal,
                    dest_hub_id: Option<i16>| {
        inputs.push(OptionInput {
            option_id: id.to_string(),
            kind,
            qty_kg: qty,
            price_per_kg: price,
            quality_factor: qf,
            transport_cost_idr: transport,
            handling_cost_idr: handling,
            escrow_fee_rate: ESCROW_RATE,
            remaining_hours_on_arrival: hours,
            critical_threshold_h: commodity.critical_threshold_h,
            route_feasible: feasible,
        });
        meta.insert(id.to_string(), (kind, route, buyer, discount, dest_hub_id));
    };

    let keep_route = shipment.route_geojson.clone();
    push(
        "keep-course",
        OptionKind::KeepCourse,
        shipment.qty_kg,
        route_price,
        keep_qf,
        Decimal::ZERO,
        Decimal::ZERO,
        eta_shelf_now,
        true,
        keep_route.clone(),
        None,
        Decimal::ZERO,
        Some(dest.id),
    );

    for (idx, (hub, price, km, duration)) in alt_options.iter().enumerate() {
        let kind = if idx % 2 == 0 {
            OptionKind::ReroutePort
        } else {
            OptionKind::ReroadLand
        };
        let duration = if kind == OptionKind::ReroutePort {
            let sea_km = geo::haversine_km((lat, lon), (hub.lat, hub.lon)) * 1.25;
            Decimal::from_f64_retain((sea_km / 28.0).max(2.0))
                .unwrap_or(*duration)
                .round_dp(2)
        } else {
            (*duration).round_dp(2)
        };
        let total = elapsed_h_decimal + duration;
        let shelf = shelf_life::compute_shelf_life(
            commodity.shelf_life_ref_h,
            commodity.q10,
            commodity.ref_temp_c,
            &[shelf_life::TempSegment {
                duration_h: elapsed_h_decimal,
                temp_c: transit_temp,
            }],
            &[shelf_life::TempSegment {
                duration_h: total,
                temp_c: transit_temp,
            }],
            commodity.q_full_h,
            commodity.critical_threshold_h,
        );
        let transport = ((*km) * Decimal::from(4200)).round_dp(2);
        let handling = (commodity.handling_per_kg * shipment.qty_kg).round_dp(2);
        let route_coords = if kind == OptionKind::ReroutePort {
            geo::sea_lane_waypoints((lat, lon), (hub.lat, hub.lon))
        } else {
            vec![[lon, lat], [hub.lon, hub.lat]]
        };
        let route = json!({
            "type": "LineString",
            "coordinates": route_coords
        });
        push(
            &format!("reroute-{}", hub.code.to_lowercase()),
            kind,
            shipment.qty_kg,
            *price,
            shelf.quality_factor_on_eta,
            transport,
            handling,
            shelf.remaining_hours_on_eta,
            shelf.remaining_hours_on_eta > Decimal::ZERO,
            route,
            None,
            Decimal::ZERO,
            Some(hub.id),
        );
    }

    if let Some((buyer, hub, price)) = &spot {
        let km = geo::haversine_km((lat, lon), (hub.lat, hub.lon)) * 1.3;
        let handling = (commodity.handling_per_kg * shipment.qty_kg).round_dp(2);
        let route = json!({
            "type": "LineString",
            "coordinates": geo::sea_lane_waypoints((lat, lon), (hub.lat, hub.lon))
        });
        push(
            "spot-sale",
            OptionKind::SpotSale,
            shipment.qty_kg,
            *price,
            current.quality_factor_on_eta.max(Decimal::new(4, 1)),
            (Decimal::from_f64_retain(km).unwrap_or_default() * Decimal::from(4200)).round_dp(2),
            handling,
            current.remaining_hours_now,
            !buyer.has_cold_storage || !commodity.requires_cold_chain,
            route,
            Some(buyer.id),
            Decimal::ZERO,
            Some(hub.id),
        );
    }

    drop(push);
    let sims = simulate_options(
        shipment.expected_revenue_idr,
        current.quality_factor_on_eta,
        &inputs,
    );
    log_tool(
        db,
        run_id,
        "simulate_options",
        json!({"shipment_id": shipment_id, "options": inputs.len()}),
        json!({"options": sims.iter().map(|s| json!({
            "option_id": s.option_id,
            "kind": s.kind.label(),
            "salvage_gain_idr": s.salvage_gain_idr.to_string(),
            "recommended": s.is_recommended,
        })).collect::<Vec<_>>()}),
        "OK",
        std::time::Instant::now().elapsed().as_millis() as i32,
    )
    .await;

    if sims.is_empty() {
        anyhow::bail!("tidak ada opsi salvage yang bisa disusun");
    }

    sqlx::query("DELETE FROM options WHERE run_id = $1")
        .bind(run_id)
        .execute(db)
        .await?;
    let mut recommended_id: Option<Uuid> = None;
    for sim in &sims {
        let (kind, route, buyer, _, dest_hub_id) = meta.get(&sim.option_id).cloned().unwrap_or((
            sim.kind,
            keep_route.clone(),
            None,
            Decimal::ZERO,
            Some(dest.id),
        ));
        let option_id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO options
                 (run_id, kind, buyer_id, dest_hub_id, qty_kg, revenue_idr, transport_cost_idr, handling_cost_idr,
                  escrow_fee_idr, salvage_value_idr, value_if_idle_idr, loss_if_idle_idr,
                  salvage_gain_idr, dp_amount, remaining_hours_on_arrival, quality_factor,
                  is_recommended, policy_passed, policy_notes, route_geojson)
               VALUES ($1,$2::option_kind,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20)
               RETURNING id"#,
        )
        .bind(run_id)
        .bind(kind.label())
        .bind(buyer)
        .bind(dest_hub_id)
        .bind(sim.qty_kg)
        .bind(sim.revenue_idr)
        .bind(sim.transport_cost_idr)
        .bind(sim.handling_cost_idr)
        .bind(sim.escrow_fee_idr)
        .bind(sim.salvage_value_idr)
        .bind(sim.value_if_idle_idr)
        .bind(idr(shipment.expected_revenue_idr - sim.salvage_value_idr))
        .bind(sim.salvage_gain_idr)
        .bind(idr(sim.revenue_idr * Decimal::new(30, 2)).max(Decimal::ONE))
        .bind(sim.remaining_hours_on_arrival)
        .bind(sim.quality_factor)
        .bind(sim.is_recommended)
        .bind(sim.policy_passed)
        .bind(json!([{"code": sim.risk_label, "action": "MONITOR"}]))
        .bind(&route)
        .fetch_one(db)
        .await?;
        if sim.is_recommended {
            recommended_id = Some(option_id);
        }
    }
    let Some(recommended_id) = recommended_id else {
        anyhow::bail!("tidak ada opsi yang lolos policy");
    };
    let recommended = sims
        .iter()
        .find(|s| s.is_recommended)
        .expect("recommended exists");

    set_state(db, run_id, AgentState::PolicyCheck).await;
    emit(
        &state,
        &tx,
        run_id,
        "run.state",
        json!({"state": "POLICY_CHECK", "findings": sims.iter().filter(|s| !s.policy_passed).count()}),
    )
    .await;
    emit(
        &state,
        &tx,
        run_id,
        "options.ready",
        json!({
            "options": sims.iter().map(|s| json!({
                "option_id": s.option_id,
                "kind": s.kind.label(),
                "salvage_gain_idr": s.salvage_gain_idr.to_string(),
                "loss_if_idle_idr": s.loss_after_salvage_idr.to_string(),
                "recommended": s.is_recommended,
                "risk": s.risk_label,
            })).collect::<Vec<_>>(),
        }),
    )
    .await;

    let approval_id = Uuid::new_v4();
    let expires = Utc::now() + ChronoDuration::minutes(30);
    let claims = crate::agent::approval_token::ApprovalClaims {
        approval_id: approval_id.to_string(),
        run_id: run_id.to_string(),
        kind: crate::agent::approval_token::ApprovalKind::Rescue,
        exp_unix: expires.timestamp(),
        jti: Uuid::new_v4().to_string(),
    };
    let token =
        crate::agent::approval_token::issue_token(state.config.app_secret.as_bytes(), &claims)
            .map_err(|err| anyhow::anyhow!("gagal membuat token persetujuan: {err:?}"))?;
    let hash = crate::agent::approval_token::token_hash(&token);
    sqlx::query(
        r#"INSERT INTO approvals
             (id, run_id, kind, option_id, status, channel, token_hash, expires_at,
              adjust_payload)
           VALUES ($1,$2,'RESCUE',$3,'PENDING','WEB',$4,$5,$6)"#,
    )
    .bind(approval_id)
    .bind(run_id)
    .bind(recommended_id)
    .bind(hash)
    .bind(expires)
    .bind(json!({
        "option_id": recommended_id,
        "risk_score": risk_score,
        "wave_m": weather.wave_m,
        "price_per_kg": route_price.to_string(),
        "captured_at": Utc::now(),
    }))
    .execute(db)
    .await?;

    if let Some(redis) = state.redis.as_deref() {
        use fred::interfaces::KeysInterface;
        use fred::types::Expiration;
        let ttl = (expires - Utc::now()).num_milliseconds().max(1000);
        let _: Result<(), _> = redis
            .set(
                format!("approval:token:{approval_id}"),
                token.clone(),
                Some(Expiration::PX(ttl)),
                None,
                false,
            )
            .await;
    }

    sqlx::query("UPDATE agent_runs SET state = 'AWAITING_HUMAN_APPROVAL' WHERE id = $1")
        .bind(run_id)
        .execute(db)
        .await?;
    emit(
        &state,
        &tx,
        run_id,
        "approval.requested",
        json!({
            "approval_id": approval_id,
            "kind": "RESCUE",
            "option_id": recommended_id,
            "candidate_city": dest.city,
            "salvage_gain_idr": recommended.salvage_gain_idr.to_string(),
            "expires_at": expires,
            "claimed_by": origin.city,
            "risk_score": risk_score,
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
