use std::sync::Arc;

use axum::extract::{Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::payments;
use crate::state::AppState;

/// POST /api/payments/midtrans/webhook — SHA512 signature check and idempotent
/// settlement keyed by `order_id`. Without `MIDTRANS_SERVER_KEY` only SIMULASI
/// notifications are accepted, so a forged live callback cannot settle a demo.
pub async fn midtrans_webhook(
    State(state): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let order_id = body
        .get("order_id")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::BadRequest("order_id wajib".into()))?
        .to_string();
    let status_code = body
        .get("status_code")
        .and_then(Value::as_str)
        .unwrap_or("200")
        .to_string();
    let gross = body
        .get("gross_amount")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let signature = body
        .get("signature_key")
        .and_then(Value::as_str)
        .unwrap_or_default();

    match state.config.midtrans_server_key.as_deref() {
        Some(key) => {
            if !payments::midtrans_signature_valid(key, &order_id, &status_code, gross, signature) {
                return Err(AppError::Unprocessable(
                    "signature_key Midtrans tidak sah".into(),
                ));
            }
        }
        None => {
            let source = body
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or("MIDTRANS");
            if source != "SIMULASI" {
                return Err(AppError::Unprocessable(
                    "MIDTRANS_SERVER_KEY belum diatur; hanya notifikasi SIMULASI diterima".into(),
                ));
            }
        }
    }

    let status = body
        .get("transaction_status")
        .and_then(Value::as_str)
        .or_else(|| body.get("status").and_then(Value::as_str))
        .unwrap_or("PENDING")
        .to_string();
    let changed = payments::settle_order(state, &order_id, &status, body).await?;
    Ok(Json(json!({
        "order_id": order_id,
        "status": status,
        "changed": changed,
        "label": if changed { "SETTLED_ONCE" } else { "IDEMPOTENT" },
    })))
}

/// POST /api/payments/{order_id}/simulate — the visible "Tandai lunas" button.
pub async fn simulate(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
    Path(order_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let owned: Option<(String,)> =
        sqlx::query_as("SELECT order_id FROM transactions WHERE order_id = $1 AND tenant_id = $2")
            .bind(&order_id)
            .bind(user.tenant_id)
            .fetch_optional(&state.db)
            .await?;
    if owned.is_none() {
        return Err(AppError::NotFound);
    }
    let changed = payments::simulate_settle(state, &order_id).await?;
    Ok(Json(json!({
        "order_id": order_id,
        "changed": changed,
        "simulated": true,
        "label": "SIMULASI",
    })))
}

type PaymentListRow = (
    String,
    String,
    String,
    rust_decimal::Decimal,
    Option<String>,
    chrono::DateTime<chrono::Utc>,
    Option<chrono::DateTime<chrono::Utc>>,
    Option<uuid::Uuid>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// GET /api/payments — recent invoices enriched with shipment route & commodity metadata.
pub async fn list(
    State(state): State<Arc<AppState>>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    let rows: Vec<PaymentListRow> = sqlx::query_as(
        r#"SELECT DISTINCT ON (t.order_id)
                  t.order_id, t.kind, t.status::text, t.amount_idr,
                  t.redirect_url, t.created_at, t.settled_at,
                  s.id, s.ref_code, oh.city, dh.city, c.name
           FROM transactions t
           LEFT JOIN approvals ap ON ap.id = t.approval_id
           LEFT JOIN agent_runs r ON r.id = ap.run_id
           LEFT JOIN shipments s ON s.id = COALESCE(
             t.shipment_id,
             r.shipment_id,
             (SELECT sh.id FROM shipments sh WHERE sh.allocation_id = r.allocation_id ORDER BY sh.departed_at DESC LIMIT 1)
           )
           LEFT JOIN hubs oh ON oh.id = s.origin_hub_id
           LEFT JOIN hubs dh ON dh.id = s.dest_hub_id
           LEFT JOIN commodities c ON c.id = s.commodity_id
           WHERE t.tenant_id = $1
           ORDER BY t.order_id, t.created_at DESC"#,
    )
    .bind(user.tenant_id)
    .fetch_all(&state.db)
    .await?;

    let mut items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let simulated = r.4.as_deref().is_some_and(|u| u.starts_with("/?"));
            json!({
                "order_id": r.0,
                "kind": r.1,
                "status": r.2,
                "amount_idr": r.3.to_string(),
                "redirect_url": r.4,
                "created_at": r.5,
                "settled_at": r.6,
                "simulated": simulated,
                "shipment_id": r.7,
                "ref_code": r.8,
                "origin_city": r.9,
                "dest_city": r.10,
                "commodity": r.11,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        b["created_at"]
            .as_str()
            .unwrap_or("")
            .cmp(a["created_at"].as_str().unwrap_or(""))
    });
    items.truncate(30);

    Ok(Json(json!({ "payments": items })))
}
