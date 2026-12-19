use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::agent::approval::{self, Channel, Decision};
use crate::auth::AuthUser;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct DecisionBody {
    pub token: Option<String>,
    pub decided_by: Option<String>,
    pub candidate_id: Option<Uuid>,
    pub option_id: Option<Uuid>,
    pub reason: Option<String>,
    pub adjust: Option<serde_json::Value>,
}

fn token_from(body: &DecisionBody, headers: &HeaderMap) -> Option<String> {
    body.token.clone().or_else(|| {
        headers
            .get("x-approval-token")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    })
}

fn decision(
    body: &DecisionBody,
    headers: &HeaderMap,
    channel: Channel,
    user: &AuthUser,
) -> Decision {
    let selected = body.candidate_id.or(body.option_id);
    Decision {
        channel,
        decided_by: body
            .decided_by
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| user.email.clone()),
        token: token_from(body, headers),
        selected_id: selected,
        adjust_payload: body
            .adjust
            .clone()
            .or_else(|| selected.map(|id| json!({"selected_id": id}))),
    }
}

async fn ensure_approval_tenant(
    state: &AppState,
    approval_id: Uuid,
    tenant_id: Uuid,
) -> Result<(), AppError> {
    let found: Option<(Uuid,)> = sqlx::query_as(
        r#"SELECT ap.id
           FROM approvals ap
           JOIN agent_runs r ON r.id = ap.run_id
           LEFT JOIN allocations al ON al.id = r.allocation_id
           LEFT JOIN shipments s ON s.id = r.shipment_id
           WHERE ap.id = $1 AND COALESCE(al.tenant_id, s.tenant_id) = $2"#,
    )
    .bind(approval_id)
    .bind(tenant_id)
    .fetch_optional(&state.db)
    .await?;
    if found.is_none() {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// POST /api/approvals/:id/approve
pub async fn approve(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<DecisionBody>,
) -> Result<Json<approval::Outcome>, AppError> {
    ensure_approval_tenant(&state, id, user.tenant_id).await?;
    let outcome =
        approval::approve(state, id, decision(&body, &headers, Channel::Web, &user)).await?;
    Ok(Json(outcome))
}

/// POST /api/approvals/:id/adjust — choose a different candidate/option in the
/// same atomic execution path; the stored status becomes ADJUSTED.
pub async fn adjust(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<DecisionBody>,
) -> Result<Json<approval::Outcome>, AppError> {
    ensure_approval_tenant(&state, id, user.tenant_id).await?;
    if body.candidate_id.is_none() && body.option_id.is_none() {
        return Err(AppError::Unprocessable(
            "candidate_id atau option_id wajib untuk penyesuaian".into(),
        ));
    }
    let outcome =
        approval::approve(state, id, decision(&body, &headers, Channel::Web, &user)).await?;
    Ok(Json(outcome))
}

/// POST /api/approvals/:id/reject
pub async fn reject(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<DecisionBody>,
) -> Result<Json<approval::Outcome>, AppError> {
    ensure_approval_tenant(&state, id, user.tenant_id).await?;
    let reason = body
        .reason
        .clone()
        .unwrap_or_else(|| "ditolak oleh pemilik".into());
    let outcome = approval::reject(
        state,
        id,
        decision(&body, &headers, Channel::Web, &user),
        &reason,
    )
    .await?;
    Ok(Json(outcome))
}

async fn pending_for_allocation(
    state: &AppState,
    allocation_id: Uuid,
    tenant_id: Uuid,
) -> Result<Uuid, AppError> {
    sqlx::query_scalar(
        r#"SELECT ap.id FROM approvals ap
           JOIN agent_runs r ON r.id = ap.run_id
           JOIN allocations al ON al.id = r.allocation_id
           WHERE r.allocation_id = $1 AND al.tenant_id = $2 AND ap.status = 'PENDING'
           ORDER BY ap.created_at DESC LIMIT 1"#,
    )
    .bind(allocation_id)
    .bind(tenant_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

/// POST /api/allocations/:id/approve|adjust|reject — convenience alias used by
/// the allocation sheet.
pub async fn allocation_action(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path((allocation_id, action)): Path<(Uuid, String)>,
    headers: HeaderMap,
    Json(body): Json<DecisionBody>,
) -> Result<Json<approval::Outcome>, AppError> {
    let approval_id = pending_for_allocation(&state, allocation_id, user.tenant_id).await?;
    match action.as_str() {
        "approve" => approve(State(state), user, Path(approval_id), headers, Json(body)).await,
        "adjust" => adjust(State(state), user, Path(approval_id), headers, Json(body)).await,
        "reject" => reject(State(state), user, Path(approval_id), headers, Json(body)).await,
        other => Err(AppError::BadRequest(format!("aksi tidak dikenal: {other}"))),
    }
}

/// GET /api/approvals/:id — exact HITL payload: top-3 candidates plus the full
/// city ledger so the owner can see what was rejected, not just the winner.
#[allow(clippy::type_complexity)]
pub async fn get_one(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    ensure_approval_tenant(&state, id, user.tenant_id).await?;
    let approval: Option<(
        Uuid,
        Uuid,
        String,
        String,
        Option<Uuid>,
        Option<DateTime<Utc>>,
        DateTime<Utc>,
        String,
    )> = sqlx::query_as(
        r#"SELECT ap.id, ap.run_id, ap.kind::text, ap.status::text, ap.candidate_id,
                  ap.expires_at, ap.created_at, r.arbitrage_mode::text
           FROM approvals ap
           JOIN agent_runs r ON r.id = ap.run_id
           WHERE ap.id = $1"#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?;
    let Some(a) = approval else {
        return Err(AppError::NotFound);
    };

    let allocation: Option<(Uuid, String, String, String, Decimal, Decimal, String)> =
        sqlx::query_as(
            r#"SELECT al.id, al.ref_code, c.name, h.code, al.qty_kg, al.cost_per_kg, al.status::text
               FROM agent_runs r
               JOIN allocations al ON al.id = r.allocation_id
               JOIN commodities c ON c.id = al.commodity_id
               JOIN hubs h ON h.id = al.origin_hub_id
               WHERE r.id = $1"#,
        )
        .bind(a.1)
        .fetch_optional(&state.db)
        .await?;

    let shipment: Option<(Uuid, String, String, String)> = sqlx::query_as(
        r#"SELECT s.id, s.ref_code, s.status::text, c.name
           FROM agent_runs r
           JOIN shipments s ON s.id = r.shipment_id
           JOIN commodities c ON c.id = s.commodity_id
           WHERE r.id = $1"#,
    )
    .bind(a.1)
    .fetch_optional(&state.db)
    .await?;

    let token = match state.redis.as_deref() {
        Some(redis) => {
            use fred::interfaces::KeysInterface;
            redis
                .get::<Option<String>, _>(format!("approval:token:{}", a.0))
                .await
                .ok()
                .flatten()
        }
        None => None,
    };

    let notifications: Vec<(Uuid, String, String, String, DateTime<Utc>)> = sqlx::query_as(
        r#"SELECT id, to_addr, body, status, created_at FROM notifications
           WHERE approval_id = $1 ORDER BY created_at DESC"#,
    )
    .bind(a.0)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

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
           WHERE ac.run_id = $1
           ORDER BY ac.rank NULLS LAST, ac.net_margin_idr DESC"#,
    )
    .bind(a.1)
    .fetch_all(&state.db)
    .await?;

    let mut top = Vec::new();
    let mut all_cities = Vec::new();
    let mut selected_buyers = Vec::new();

    for c in candidates {
        let row = json!({
            "id": c.id,
            "hub_code": c.hub_code,
            "city": c.city,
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
        });
        all_cities.push(json!({
            "hub_code": row["hub_code"],
            "city": row["city"],
            "net_margin_idr": row["net_margin_idr"],
            "rank": row["rank"],
            "policy_passed": row["policy_passed"],
        }));
        if (1..=3).contains(&c.rank) && top.len() < 3 {
            top.push(row);
        }
    }

    if let Some(candidate_id) = a.4 {
        let buyers: Vec<(String, String, Decimal, Decimal, Decimal)> = sqlx::query_as(
            r#"SELECT b.name, b.type, cba.alloc_kg, cba.unit_price, cba.match_score
               FROM candidate_buyer_allocations cba
               JOIN buyers b ON b.id = cba.buyer_id
               WHERE cba.candidate_id = $1
               ORDER BY cba.match_score DESC"#,
        )
        .bind(candidate_id)
        .fetch_all(&state.db)
        .await?;
        selected_buyers = buyers
            .into_iter()
            .map(|b| {
                json!({
                    "name": b.0,
                    "type": b.1,
                    "alloc_kg": b.2.to_string(),
                    "unit_price": b.3.to_string(),
                    "match_score": b.4.to_string(),
                })
            })
            .collect();
    }

    Ok(Json(json!({
        "approval_id": a.0,
        "run_id": a.1,
        "kind": a.2,
        "status": a.3,
        "candidate_id": a.4,
        "expires_at": a.5,
        "created_at": a.6,
        "mode": a.7,
        "token": token,
        "allocation": allocation.map(|al| json!({
            "id": al.0,
            "ref_code": al.1,
            "commodity": al.2,
            "origin_hub_code": al.3,
            "qty_kg": al.4.to_string(),
            "cost_per_kg": al.5.to_string(),
            "status": al.6,
        })),
        "shipment": shipment.map(|s| json!({
            "id": s.0, "ref_code": s.1, "status": s.2, "commodity": s.3
        })),
        "notifications": notifications.into_iter().map(|n| json!({
            "id": n.0, "to": n.1, "body": n.2, "status": n.3, "created_at": n.4
        })).collect::<Vec<_>>(),
        "candidates": top,
        "buyers": selected_buyers,
        "all_cities": all_cities,
    })))
}
