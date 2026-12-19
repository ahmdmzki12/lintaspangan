use std::sync::Arc;

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::agent::approval_token::{self, ApprovalClaims, ApprovalKind};
use crate::agent::contract::{draft_contract, ContractData};
use crate::agent::events;
use crate::domain::money::idr;
use crate::error::AppError;
use crate::notify;
use crate::payments;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Web,
    WhatsApp,
}
impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Web => "WEB",
            Self::WhatsApp => "WHATSAPP",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub channel: Channel,
    pub decided_by: String,
    pub token: Option<String>,
    pub selected_id: Option<Uuid>,
    pub adjust_payload: Option<Value>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Outcome {
    pub approval_id: Uuid,
    pub run_id: Uuid,
    pub status: String,
    pub shipment_id: Option<Uuid>,
    pub contract_id: Option<Uuid>,
    pub order_id: Option<String>,
    pub redirect_url: Option<String>,
    pub simulated_payment: bool,
    pub notification_id: Option<Uuid>,
    #[serde(with = "rust_decimal::serde::str")]
    pub dp_amount: Decimal,
    pub invoice_kind: String,
}

type ApprovalRowTuple = (
    Uuid,
    String,
    String,
    Option<Uuid>,
    Option<Uuid>,
    DateTime<Utc>,
    Value,
);

type RescueApprovalTuple = (
    Uuid,
    Uuid,
    String,
    Option<Uuid>,
    Option<i16>,
    Option<String>,
    Decimal,
    Decimal,
    Decimal,
    Decimal,
    Value,
    Decimal,
    Decimal,
    i32,
    String,
);

struct ApprovalRow {
    run_id: Uuid,
    kind: String,
    status: String,
    candidate_id: Option<Uuid>,
    option_id: Option<Uuid>,
    expires_at: DateTime<Utc>,
    snapshot: Value,
}

async fn lock_approval(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
) -> Result<ApprovalRow, AppError> {
    let row: Option<ApprovalRowTuple> = sqlx::query_as(
        r#"SELECT run_id, kind::text, status::text, candidate_id, option_id, expires_at,
                  COALESCE(adjust_payload, '{}'::jsonb) FROM approvals WHERE id=$1 FOR UPDATE"#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((run_id, kind, status, candidate_id, option_id, expires_at, snapshot)) = row else {
        return Err(AppError::NotFound);
    };
    Ok(ApprovalRow {
        run_id,
        kind,
        status,
        candidate_id,
        option_id,
        expires_at,
        snapshot,
    })
}

async fn consume_token(
    state: &AppState,
    id: Uuid,
    channel: Channel,
    token: Option<&str>,
) -> Result<(), AppError> {
    if channel == Channel::WhatsApp && token.is_none() {
        return Err(AppError::Unprocessable(
            "token persetujuan wajib untuk WhatsApp".into(),
        ));
    }
    let Some(token) = token else { return Ok(()) };
    let claims = approval_token::verify_token(
        state.config.app_secret.as_bytes(),
        token,
        Utc::now().timestamp(),
    )
    .map_err(|e| AppError::Unprocessable(format!("token persetujuan tidak sah: {e:?}")))?;
    if claims.approval_id != id.to_string() {
        return Err(AppError::Unprocessable(
            "token bukan untuk persetujuan ini".into(),
        ));
    }
    if let Some(redis) = state.redis.as_deref() {
        use fred::{
            interfaces::KeysInterface,
            types::{Expiration, SetOptions},
        };
        let ttl = ((claims.exp_unix - Utc::now().timestamp()) * 1000).max(1000);
        let got: Option<String> = redis
            .set(
                format!("wa:token:{}", claims.jti),
                "used",
                Some(Expiration::PX(ttl)),
                Some(SetOptions::NX),
                false,
            )
            .await
            .map_err(|e| AppError::Redis(e.to_string()))?;
        if got.is_none() {
            return Err(AppError::Conflict("token sudah dipakai".into()));
        }
    }
    let n = sqlx::query(
        "INSERT INTO used_tokens(jti,approval_id,channel) VALUES($1,$2,$3) ON CONFLICT DO NOTHING",
    )
    .bind(&claims.jti)
    .bind(id)
    .bind(channel.label())
    .execute(&state.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict("token sudah dipakai".into()));
    }
    Ok(())
}

struct ApprovalLock {
    key: String,
    token: Option<String>,
}
impl ApprovalLock {
    async fn acquire(state: &AppState, id: Uuid) -> Result<Self, AppError> {
        let key = format!("lock:approval:{id}");
        let Some(redis) = state.redis.as_deref() else {
            return Ok(Self { key, token: None });
        };
        use fred::{
            interfaces::KeysInterface,
            types::{Expiration, SetOptions},
        };
        let token = Uuid::new_v4().to_string();
        let got: Option<String> = redis
            .set(
                key.clone(),
                token.clone(),
                Some(Expiration::PX(15000)),
                Some(SetOptions::NX),
                false,
            )
            .await
            .map_err(|e| AppError::Redis(e.to_string()))?;
        if got.is_none() {
            return Err(AppError::Conflict(
                "persetujuan sedang diproses oleh permintaan lain".into(),
            ));
        }
        Ok(Self {
            key,
            token: Some(token),
        })
    }
    async fn release(self, state: &AppState) {
        if let (Some(redis), Some(token)) = (state.redis.as_deref(), self.token) {
            use fred::interfaces::KeysInterface;
            let current: Option<String> = redis.get(&self.key).await.ok().flatten();
            if current.as_deref() == Some(&token) {
                let _: Result<i64, _> = redis.del(&self.key).await;
            }
        }
    }
}

pub async fn approve(
    state: Arc<AppState>,
    id: Uuid,
    decision: Decision,
) -> Result<Outcome, AppError> {
    let lock = ApprovalLock::acquire(&state, id).await?;
    let result = approve_locked(state.clone(), id, decision).await;
    lock.release(&state).await;
    result
}

async fn approve_locked(
    state: Arc<AppState>,
    id: Uuid,
    decision: Decision,
) -> Result<Outcome, AppError> {
    let mut tx = state.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    let ap = lock_approval(&mut tx, id).await?;
    if ap.status != "PENDING" {
        return Err(if ap.status == "EXPIRED" {
            AppError::Gone("persetujuan sudah kedaluwarsa".into())
        } else {
            AppError::Conflict(format!("persetujuan sudah diputuskan ({})", ap.status))
        });
    }
    if ap.expires_at < Utc::now() {
        sqlx::query("UPDATE approvals SET status='EXPIRED', decided_at=now() WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE agent_runs SET state='EXPIRED',finished_at=now() WHERE id=$1")
            .bind(ap.run_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE allocations SET status='EXPIRED' WHERE id=(SELECT allocation_id FROM agent_runs WHERE id=$1)").bind(ap.run_id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(AppError::Gone("persetujuan sudah kedaluwarsa".into()));
    }
    if revalidate_pending(state.clone(), &ap).await? {
        // Release the row lock before superseding on a separate transaction.
        tx.rollback().await?;
        supersede(state.clone(), id, &ap).await?;
        return Err(AppError::Unprocessable("approval superseded: kondisi harga/cuaca bergeser lebih dari 10%; tinjau proposal baru".into()));
    }
    consume_token(&state, id, decision.channel, decision.token.as_deref()).await?;
    let status = if decision.selected_id.is_some() {
        "ADJUSTED"
    } else {
        "APPROVED"
    };
    let outcome = if ap.kind == "ALLOCATION" {
        approve_allocation(&mut tx, id, &ap, &decision, status).await?
    } else {
        approve_rescue(&mut tx, id, &ap, &decision, status).await?
    };
    sqlx::query("UPDATE agent_runs SET state='EXECUTING_ACTION' WHERE id=$1")
        .bind(ap.run_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    post_commit(&state, id, ap.run_id, &outcome).await
}

async fn revalidate_pending(state: Arc<AppState>, ap: &ApprovalRow) -> Result<bool, AppError> {
    if ap.snapshot.is_null() || ap.snapshot.as_object().is_none_or(|o| o.is_empty()) {
        return Ok(false);
    }
    let location: Option<(i16, String)> = if ap.kind == "ALLOCATION" {
        sqlx::query_as("SELECT a.commodity_id,h.code FROM agent_runs r JOIN allocations a ON a.id=r.allocation_id JOIN allocation_candidates c ON c.id=$2 AND c.run_id=r.id JOIN hubs h ON h.id=c.dest_hub_id WHERE r.id=$1")
            .bind(ap.run_id).bind(ap.candidate_id).fetch_optional(&state.db).await?
    } else {
        sqlx::query_as("SELECT s.commodity_id,h.code FROM agent_runs r JOIN shipments s ON s.id=r.shipment_id JOIN hubs h ON h.id=s.dest_hub_id WHERE r.id=$1")
            .bind(ap.run_id).fetch_optional(&state.db).await?
    };
    let (commodity, hub_code) = location.ok_or_else(|| {
        AppError::Internal("snapshot persetujuan tidak dapat diverifikasi".into())
    })?;
    let prices = crate::providers::price::resolver::resolve_prices(
        &state.db,
        state.redis.as_deref(),
        commodity,
        None,
    )
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    let current = prices
        .iter()
        .find(|p| p.hub_code == hub_code)
        .map(|p| p.price_per_kg);
    let old = ap
        .snapshot
        .get("price_per_kg")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<Decimal>().ok());
    let deviation = match (old, current) {
        (Some(a), Some(b)) if a > Decimal::ZERO => ((b - a).abs() / a).to_f64().unwrap_or(0.0),
        (None, _) | (_, None) => 0.0,
        _ => 0.0,
    };
    let mut risk_shift = false;
    if ap.kind == "RESCUE" {
        let shipment: Option<Uuid> =
            sqlx::query_scalar("SELECT shipment_id FROM agent_runs WHERE id=$1")
                .bind(ap.run_id)
                .fetch_optional(&state.db)
                .await?;
        if let Some(sid) = shipment {
            let risk: Option<Decimal> =
                sqlx::query_scalar("SELECT risk_score FROM shipments WHERE id=$1")
                    .bind(sid)
                    .fetch_optional(&state.db)
                    .await?;
            let oldrisk = ap
                .snapshot
                .get("risk_score")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            risk_shift = risk
                .map(|v| v.to_f64().unwrap_or(0.0) > oldrisk + 10.0)
                .unwrap_or(false);
        }
    }
    Ok(deviation > 0.10 || risk_shift)
}

async fn supersede(state: Arc<AppState>, id: Uuid, ap: &ApprovalRow) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;
    let changed=sqlx::query("UPDATE approvals SET status='EXPIRED',decided_at=now(),reason='SUPERSEDED' WHERE id=$1 AND status='PENDING'").bind(id).execute(&mut *tx).await?.rows_affected();
    if changed == 0 {
        return Err(AppError::Conflict("persetujuan sudah diputuskan".into()));
    }
    let new_id = Uuid::new_v4();
    let expires = Utc::now() + ChronoDuration::minutes(30);
    let claims = ApprovalClaims {
        approval_id: new_id.to_string(),
        run_id: ap.run_id.to_string(),
        kind: if ap.kind == "RESCUE" {
            ApprovalKind::Rescue
        } else {
            ApprovalKind::Allocation
        },
        exp_unix: expires.timestamp(),
        jti: Uuid::new_v4().to_string(),
    };
    let token = approval_token::issue_token(state.config.app_secret.as_bytes(), &claims)
        .map_err(|e| AppError::Internal(format!("gagal membuat token pengganti: {e:?}")))?;
    let hash = approval_token::token_hash(&token);
    let delivery_token = token.clone();
    let mut snapshot = ap.snapshot.clone();
    snapshot["supersedes_id"] = json!(id);
    // The replacement snapshot is explicitly marked for a fresh review. Do not
    // silently imply that the old candidate's economics are current.
    snapshot["requires_reanalysis"] = json!(true);
    let candidate = ap.candidate_id;
    let option = ap.option_id;
    sqlx::query("INSERT INTO approvals(id,run_id,kind,candidate_id,option_id,status,channel,token_hash,expires_at,adjust_payload) VALUES($1,$2,$3::approval_kind,$4,$5,'PENDING','WEB',$6,$7,$8)")
        .bind(new_id).bind(ap.run_id).bind(&ap.kind).bind(candidate).bind(option).bind(hash).bind(expires).bind(snapshot).execute(&mut *tx).await?;
    if let Some(redis) = state.redis.as_deref() {
        use fred::{interfaces::KeysInterface, types::Expiration};
        let ttl = (expires - Utc::now()).num_milliseconds().max(1000);
        redis
            .set::<(), _, _>(
                format!("approval:token:{new_id}"),
                token,
                Some(Expiration::PX(ttl)),
                None,
                false,
            )
            .await
            .map_err(|e| AppError::Redis(e.to_string()))?;
    }
    events::append(
        &state.db,
        state.redis.as_deref(),
        &state.events,
        ap.run_id,
        "approval.superseded",
        json!({"approval_id":id,"replacement_approval_id":new_id,"expires_at":expires,"requires_reanalysis":true}),
    )
    .await
    .map_err(|e| AppError::Internal(format!("gagal mencatat event superseding: {e}")))?;
    tx.commit().await?;
    if ap.kind == "ALLOCATION" {
        let link = format!(
            "{}/approvals/{}?token={}",
            state.config.public_base_url.trim_end_matches('/'),
            new_id,
            delivery_token
        );
        let _ = notify::send_or_simulate(
            &state,
            new_id,
            "",
            &format!("Tinjau proposal pengganti: {link}"),
        )
        .await;
    }
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
struct CandidateDetail {
    id: Uuid,
    allocation_id: Uuid,
    dest_hub_id: i16,
    commodity_id: i16,
    leg_kind: String,
    city: String,
    name: String,
    qty_kg: Decimal,
    cost_per_kg: Decimal,
    qty_arrive_kg: Decimal,
    revenue_idr: Decimal,
    escrow_fee_idr: Decimal,
    net_margin_idr: Decimal,
    dp_amount: Decimal,
    price_per_kg: Decimal,
    duration_h: Decimal,
    remaining_hours_on_arrival: Decimal,
    route_geojson: Value,
}

async fn approve_allocation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    approval_id: Uuid,
    ap: &ApprovalRow,
    d: &Decision,
    status: &str,
) -> Result<Outcome, AppError> {
    let candidate = d
        .selected_id
        .or(ap.candidate_id)
        .ok_or_else(|| AppError::Unprocessable("persetujuan alokasi tanpa kandidat".into()))?;
    let row: Option<CandidateDetail> = sqlx::query_as(r#"SELECT ac.id,ac.allocation_id,ac.dest_hub_id,al.commodity_id,ac.leg_kind,h.city,c.name,al.qty_kg,al.cost_per_kg,ac.qty_arrive_kg,ac.revenue_idr,ac.escrow_fee_idr,ac.net_margin_idr,ac.dp_amount,ac.price_per_kg,ac.duration_h,ac.remaining_hours_on_arrival,ac.route_geojson FROM allocation_candidates ac JOIN allocations al ON al.id=ac.allocation_id JOIN hubs h ON h.id=ac.dest_hub_id JOIN commodities c ON c.id=al.commodity_id WHERE ac.id=$1 AND ac.run_id=$2"#).bind(candidate).bind(ap.run_id).fetch_optional(&mut **tx).await?;
    let Some(c) = row else {
        return Err(AppError::Unprocessable(
            "kandidat tidak ditemukan pada run ini".into(),
        ));
    };
    let buyers: Vec<(Uuid, Decimal)> = sqlx::query_as(
        "SELECT buyer_id,alloc_kg FROM candidate_buyer_allocations WHERE candidate_id=$1",
    )
    .bind(c.id)
    .fetch_all(&mut **tx)
    .await?;
    let (origin, tenant_id, created_by_user_id, alloc_manifest): (
        String,
        Uuid,
        Option<Uuid>,
        Value,
    ) = sqlx::query_as(
        "SELECT h.city, a.tenant_id, a.created_by_user_id, a.manifest
             FROM allocations a JOIN hubs h ON h.id=a.origin_hub_id WHERE a.id=$1",
    )
    .bind(c.allocation_id)
    .fetch_one(&mut **tx)
    .await?;
    let shipment_manifest = if alloc_manifest.as_array().is_some_and(|a| !a.is_empty()) {
        alloc_manifest
    } else {
        json!([{
            "commodity_id": c.commodity_id,
            "name": c.name,
            "qty_kg": c.qty_kg.to_string(),
            "dest_price_per_kg": c.price_per_kg.to_string(),
        }])
    };
    let now = Utc::now();
    let eta =
        now + ChronoDuration::seconds((c.duration_h * Decimal::from(3600)).to_i64().unwrap_or(0));
    let reference = format!(
        "SHP-{}-{}",
        now.format("%Y%m%d-%H%M%S"),
        &Uuid::new_v4().simple().to_string()[..6]
    );
    let shipment: Uuid = sqlx::query_scalar(
        r#"INSERT INTO shipments(ref_code,allocation_id,candidate_id,commodity_id,origin_hub_id,dest_hub_id,qty_kg,cargo_value,expected_revenue_idr,departed_at,eta,route_geojson,status,risk_score,remaining_shelf_h,next_scan_at,vehicle_kind,tenant_id,created_by_user_id,manifest)
           VALUES($1,$2,$3,$4,(SELECT origin_hub_id FROM allocations WHERE id=$2),$5,$6,$7,$8,$9,$10,$11,'IN_TRANSIT',0,$12,now(),$13,$14,$15,$16)
           RETURNING id"#,
    )
    .bind(&reference)
    .bind(c.allocation_id)
    .bind(c.id)
    .bind(c.commodity_id)
    .bind(c.dest_hub_id)
    .bind(c.qty_arrive_kg.round_dp(2))
    .bind(idr(c.cost_per_kg * c.qty_kg))
    .bind(c.revenue_idr)
    .bind(now)
    .bind(eta)
    .bind(&c.route_geojson)
    .bind(c.remaining_hours_on_arrival)
    .bind(&c.leg_kind)
    .bind(tenant_id)
    .bind(created_by_user_id)
    .bind(&shipment_manifest)
    .fetch_one(&mut **tx)
    .await?;
    let dp = if c.dp_amount > Decimal::ZERO {
        c.dp_amount
    } else {
        idr(c.net_margin_idr * Decimal::new(30, 2)).max(Decimal::ONE)
    };
    let body = draft_contract(&ContractData {
        contract_no: format!("KTR-{reference}"),
        version: 1,
        seller_name: format!("Petani {origin}"),
        buyer_name: format!("{} pembeli {}", buyers.len(), c.city),
        commodity_name: c.name,
        qty_kg: c.qty_arrive_kg,
        price_per_kg: c.price_per_kg,
        total_idr: idr(c.qty_arrive_kg * c.price_per_kg),
        escrow_idr: c.escrow_fee_idr,
        origin,
        dest: c.city,
        eta: eta.to_rfc3339(),
    });
    let contract:Uuid=sqlx::query_scalar("INSERT INTO contracts(shipment_id,approval_id,version,buyer_ids,revenue_idr,body_md) VALUES($1,$2,1,$3,$4,$5) RETURNING id").bind(shipment).bind(approval_id).bind(buyers.iter().map(|b|b.0).collect::<Vec<_>>()).bind(c.revenue_idr).bind(body).fetch_one(&mut **tx).await?;
    let n = sqlx::query(
        "UPDATE allocations SET status='LOCKED' WHERE id=$1 AND status='AWAITING_APPROVAL'",
    )
    .bind(c.allocation_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict("alokasi sudah terkunci".into()));
    }
    mark_decided(tx, approval_id, status, d, Some(c.id), None).await?;
    Ok(Outcome {
        approval_id,
        run_id: ap.run_id,
        status: status.into(),
        shipment_id: Some(shipment),
        contract_id: Some(contract),
        order_id: None,
        redirect_url: None,
        simulated_payment: false,
        notification_id: None,
        dp_amount: dp,
        invoice_kind: "DP".into(),
    })
}

async fn approve_rescue(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    approval_id: Uuid,
    ap: &ApprovalRow,
    d: &Decision,
    status: &str,
) -> Result<Outcome, AppError> {
    let option = d
        .selected_id
        .or(ap.option_id)
        .ok_or_else(|| AppError::Unprocessable("persetujuan rescue tanpa opsi".into()))?;
    let row: Option<RescueApprovalTuple> = sqlx::query_as(
        r#"SELECT o.id,r.shipment_id,o.kind::text,o.buyer_id,o.dest_hub_id,dh.city,o.qty_kg,
                  o.revenue_idr,o.escrow_fee_idr,o.dp_amount,
                  COALESCE(o.route_geojson,s.route_geojson),
                  o.remaining_hours_on_arrival,o.quality_factor,s.version,s.ref_code
           FROM options o
           JOIN agent_runs r ON r.id=o.run_id
           JOIN shipments s ON s.id=r.shipment_id
           LEFT JOIN hubs dh ON dh.id=o.dest_hub_id
           WHERE o.id=$1 AND r.id=$2"#,
    )
    .bind(option)
    .bind(ap.run_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((
        option,
        shipment,
        kind,
        buyer,
        dest_hub_id,
        dest_city,
        qty,
        revenue,
        escrow,
        dp,
        route,
        remaining,
        _,
        version,
        reference,
    )) = row
    else {
        return Err(AppError::Unprocessable(
            "opsi tidak ditemukan pada shipment ini".into(),
        ));
    };
    let next = if kind == "SPOT_SALE" {
        "SALVAGED"
    } else if kind == "KEEP_COURSE" {
        "IN_TRANSIT"
    } else {
        "DIVERTED"
    };
    let eta = Utc::now()
        + ChronoDuration::seconds((remaining * Decimal::from(3600)).to_i64().unwrap_or(0));
    let upd = sqlx::query(
        r#"UPDATE shipments
           SET status=$2::shipment_status,
               dest_hub_id=COALESCE($8, dest_hub_id),
               route_geojson=$3,
               eta=$4,
               remaining_shelf_h=$5,
               risk_score=CASE WHEN $2='SALVAGED' THEN 0 ELSE 25 END,
               version=version+1,
               updated_at=now(),
               next_scan_at=CASE WHEN $2='SALVAGED' THEN NULL ELSE now()+INTERVAL '10 minutes' END,
               current_route_id=$6
           WHERE id=$1 AND version=$7"#,
    )
    .bind(shipment)
    .bind(next)
    .bind(&route)
    .bind(eta)
    .bind(remaining)
    .bind(&kind)
    .bind(version)
    .bind(dest_hub_id)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if upd == 0 {
        return Err(AppError::Conflict(
            "shipment berubah; muat ulang sebelum menyetujui".into(),
        ));
    }
    let prev: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contracts WHERE shipment_id=$1 ORDER BY version DESC LIMIT 1",
    )
    .bind(shipment)
    .fetch_optional(&mut **tx)
    .await?;
    let ver = version.max(1) + 1;
    let buyer_ids: Vec<Uuid> = buyer.into_iter().collect();
    let body = draft_contract(&ContractData {
        contract_no: format!("KTR-{reference}"),
        version: ver as u32,
        seller_name: "Pemilik muatan".into(),
        buyer_name: "Pembeli pengalihan".into(),
        commodity_name: "Muatan dialihkan".into(),
        qty_kg: qty,
        price_per_kg: if qty > Decimal::ZERO {
            revenue / qty
        } else {
            Decimal::ZERO
        },
        total_idr: revenue,
        escrow_idr: escrow,
        origin: "Rute berjalan".into(),
        dest: dest_city.unwrap_or_else(|| kind.clone()),
        eta: eta.to_rfc3339(),
    });
    let contract:Uuid=sqlx::query_scalar("INSERT INTO contracts(shipment_id,approval_id,version,supersedes_id,buyer_ids,revenue_idr,body_md) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id").bind(shipment).bind(approval_id).bind(ver).bind(prev).bind(&buyer_ids).bind(revenue).bind(body).fetch_one(&mut **tx).await?;
    let amount = if dp > Decimal::ZERO {
        dp
    } else {
        idr(revenue * Decimal::new(5, 2)).max(Decimal::ONE)
    };
    mark_decided(tx, approval_id, status, d, None, Some(option)).await?;
    Ok(Outcome {
        approval_id,
        run_id: ap.run_id,
        status: status.into(),
        shipment_id: Some(shipment),
        contract_id: Some(contract),
        order_id: None,
        redirect_url: None,
        simulated_payment: true,
        notification_id: None,
        dp_amount: amount,
        invoice_kind: "ADJUSTMENT".into(),
    })
}

async fn mark_decided(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    status: &str,
    d: &Decision,
    candidate: Option<Uuid>,
    option: Option<Uuid>,
) -> Result<(), AppError> {
    let n=sqlx::query("UPDATE approvals SET status=$2::approval_status,channel=$3,decided_by=$4,adjust_payload=COALESCE($5,adjust_payload),decided_at=now(),candidate_id=COALESCE($6,candidate_id),option_id=COALESCE($7,option_id) WHERE id=$1 AND status='PENDING'").bind(id).bind(status).bind(d.channel.label()).bind(&d.decided_by).bind(d.adjust_payload.clone()).bind(candidate).bind(option).execute(&mut **tx).await?.rows_affected();
    if n == 0 {
        return Err(AppError::Conflict(
            "persetujuan sudah diputuskan oleh permintaan lain".into(),
        ));
    }
    Ok(())
}

async fn post_commit(
    state: &AppState,
    id: Uuid,
    run: Uuid,
    outcome: &Outcome,
) -> Result<Outcome, AppError> {
    let state = Arc::new(state.clone());
    let mut out = outcome.clone();
    if let Some(shipment) = out.shipment_id {
        let _ = sqlx::query("INSERT INTO outbox(topic,payload) VALUES('shipment.created',$1)")
            .bind(json!({"shipment_id":shipment,"approval_id":id}))
            .execute(&state.db)
            .await;
        crate::agent::watchdog::register(state.clone(), shipment, Utc::now()).await;
    }
    let token = approval_token_for(state.clone(), id).await;
    let amount = out.dp_amount.max(Decimal::ONE);
    let kind = if out.invoice_kind.is_empty() {
        "DP"
    } else {
        out.invoice_kind.as_str()
    };
    let link = payments::create_invoice(
        state.clone(),
        kind,
        Some(id),
        out.contract_id,
        out.shipment_id,
        run,
        &id.to_string(),
        amount,
        amount,
    )
    .await?;
    out.order_id = Some(link.order_id.clone());
    out.redirect_url = Some(link.redirect_url.clone());
    out.simulated_payment = link.simulated;
    if let Some(token) = token {
        if let Ok((to, city, commodity, qty, margin)) = notify_context(&state, id).await {
            let summary = notify::build_wa_summary(
                &state.config.public_base_url,
                &token,
                "Persetujuan pengiriman",
                &city,
                margin,
                qty,
                &commodity,
            );
            if let Ok(nid) = notify::send_or_simulate(&state, id, &to, &summary.body).await {
                out.notification_id = Some(nid);
            }
        }
    }
    let _=events::append(&state.db,state.redis.as_deref(),&state.events,run,"approval.decided",json!({"approval_id":id,"status":out.status,"shipment_id":out.shipment_id,"contract_id":out.contract_id,"channel":"WEB"})).await;
    let _=events::append(&state.db,state.redis.as_deref(),&state.events,run,"payment.created",json!({"order_id":out.order_id,"redirect_url":out.redirect_url,"simulated":out.simulated_payment,"amount_idr":amount.to_string()})).await;
    Ok(out)
}
async fn approval_token_for(state: Arc<AppState>, id: Uuid) -> Option<String> {
    use fred::interfaces::KeysInterface;
    state
        .redis
        .as_deref()?
        .get(format!("approval:token:{id}"))
        .await
        .ok()
        .flatten()
}
#[allow(clippy::type_complexity)]
async fn notify_context(
    state: &AppState,
    id: Uuid,
) -> anyhow::Result<(String, String, String, Decimal, Decimal)> {
    let row:Option<(Option<String>,String,String,Decimal,Decimal)>=sqlx::query_as(r#"SELECT COALESCE(b.wa_msisdn,'+6281200000000'),h.city,c.name,COALESCE(ac.qty_arrive_kg,s.qty_kg,1),COALESCE(ac.net_margin_idr,0) FROM approvals ap JOIN agent_runs r ON r.id=ap.run_id LEFT JOIN allocation_candidates ac ON ac.id=ap.candidate_id LEFT JOIN allocations al ON al.id=r.allocation_id LEFT JOIN hubs h ON h.id=COALESCE(ac.dest_hub_id,al.origin_hub_id) LEFT JOIN commodities c ON c.id=al.commodity_id LEFT JOIN shipments s ON s.id=r.shipment_id LEFT JOIN candidate_buyer_allocations cba ON cba.candidate_id=ac.id LEFT JOIN buyers b ON b.id=cba.buyer_id WHERE ap.id=$1 LIMIT 1"#).bind(id).fetch_optional(&state.db).await?;
    let (wa, city, commodity, qty, margin) = row.unwrap_or((
        Some("+6281200000000".into()),
        "tujuan".into(),
        "muatan".into(),
        Decimal::ONE,
        Decimal::ZERO,
    ));
    Ok((
        wa.unwrap_or_else(|| "+6281200000000".into()),
        city,
        commodity,
        qty,
        margin,
    ))
}

pub async fn reject(
    state: Arc<AppState>,
    id: Uuid,
    d: Decision,
    reason: &str,
) -> Result<Outcome, AppError> {
    let lock = ApprovalLock::acquire(&state, id).await?;
    let result = reject_locked(state.clone(), id, d, reason).await;
    lock.release(&state).await;
    result
}
async fn reject_locked(
    state: Arc<AppState>,
    id: Uuid,
    d: Decision,
    reason: &str,
) -> Result<Outcome, AppError> {
    let mut tx = state.db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    let ap = lock_approval(&mut tx, id).await?;
    if ap.status != "PENDING" {
        return Err(AppError::Conflict(format!(
            "persetujuan sudah diputuskan ({})",
            ap.status
        )));
    }
    consume_token(&state, id, d.channel, d.token.as_deref()).await?;
    let n=sqlx::query("UPDATE approvals SET status='REJECTED',channel=$2,decided_by=$3,reason=$4,decided_at=now() WHERE id=$1 AND status='PENDING'").bind(id).bind(d.channel.label()).bind(&d.decided_by).bind(reason).execute(&mut *tx).await?.rows_affected();
    if n == 0 {
        return Err(AppError::Conflict("persetujuan sudah diputuskan".into()));
    }
    sqlx::query("UPDATE agent_runs SET state='REJECTED',finished_at=now() WHERE id=$1")
        .bind(ap.run_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE allocations SET status='REJECTED' WHERE id=(SELECT allocation_id FROM agent_runs WHERE id=$1)").bind(ap.run_id).execute(&mut *tx).await?;
    tx.commit().await?;
    let _ = events::append(
        &state.db,
        state.redis.as_deref(),
        &state.events,
        ap.run_id,
        "approval.rejected",
        json!({"approval_id":id,"reason":reason}),
    )
    .await;
    Ok(Outcome {
        approval_id: id,
        run_id: ap.run_id,
        status: "REJECTED".into(),
        shipment_id: None,
        contract_id: None,
        order_id: None,
        redirect_url: None,
        simulated_payment: false,
        notification_id: None,
        dp_amount: Decimal::ZERO,
        invoice_kind: String::new(),
    })
}
pub fn is_expired(exp: DateTime<Utc>) -> bool {
    exp < Utc::now()
}
pub fn status_for_adjustment(selected: bool) -> &'static str {
    if selected {
        "ADJUSTED"
    } else {
        "APPROVED"
    }
}
pub fn kind_label(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Allocation => "ALLOCATION",
        ApprovalKind::Rescue => "RESCUE",
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjustment_status_is_explicit() {
        assert_eq!(status_for_adjustment(true), "ADJUSTED");
        assert_eq!(status_for_adjustment(false), "APPROVED");
        assert_eq!(kind_label(ApprovalKind::Rescue), "RESCUE");
    }
}
