use std::sync::Arc;

use chrono::Utc;
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::agent::events;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct PaymentLink {
    pub order_id: String,
    pub kind: String,
    pub amount_idr: String,
    pub status: String,
    pub redirect_url: String,
    /// True when Midtrans is not configured and the demo settles locally.
    pub simulated: bool,
}

/// Midtrans caps `order_id` at 50 characters, so keep it compact while still
/// deterministic: `ACO-{run12}-{subject12}-v{n}`.
pub fn make_order_id(run_id: Uuid, subject: &str, version: i32) -> String {
    let run = run_id.simple().to_string();
    let clean: String = subject
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let subject = if clean.is_empty() {
        "none".to_string()
    } else {
        clean.chars().take(12).collect()
    };
    format!("ACO-{}-{}-v{}", &run[..run.len().min(12)], subject, version)
}

/// Create the DP transaction. `order_id` is the idempotency key:
/// `ACO-{run}-{subject}-v{n}`. Midtrans Sandbox is used only when a server key is
/// present; otherwise the demo creates a clearly labelled SIMULASI payment and
/// settles it locally after a short delay.
pub async fn create_dp(
    state: Arc<AppState>,
    approval_id: Uuid,
    contract_id: Option<Uuid>,
    run_id: Uuid,
    subject: &str,
    amount: Decimal,
    expected_amount: Decimal,
) -> Result<PaymentLink, AppError> {
    create_invoice(
        state,
        "DP",
        Some(approval_id),
        contract_id,
        None,
        run_id,
        subject,
        amount,
        expected_amount,
    )
    .await
}

/// Create a Midtrans Snap (or SIMULASI fallback) invoice for DP, reroute
/// adjustment (`ADJUSTMENT`), or arrival settlement (`FINAL`).
#[allow(clippy::too_many_arguments)]
pub async fn create_invoice(
    state: Arc<AppState>,
    kind: &str,
    approval_id: Option<Uuid>,
    contract_id: Option<Uuid>,
    shipment_id: Option<Uuid>,
    run_id: Uuid,
    subject: &str,
    amount: Decimal,
    expected_amount: Decimal,
) -> Result<PaymentLink, AppError> {
    if amount <= Decimal::ZERO {
        return Err(AppError::Unprocessable(
            "amount_idr invoice harus > 0".to_string(),
        ));
    }
    if amount != expected_amount {
        return Err(AppError::Unprocessable(format!(
            "amount_idr {amount} tidak sama dengan nilai tagihan {expected_amount}"
        )));
    }

    let version = match kind {
        "ADJUSTMENT" => 2,
        "FINAL" => 3,
        _ => 1,
    };
    let order_id = make_order_id(run_id, subject, version);
    let resolved_tenant_id: Uuid = if let Some(sid) = shipment_id {
        sqlx::query_scalar("SELECT tenant_id FROM shipments WHERE id = $1")
            .bind(sid)
            .fetch_optional(&state.db)
            .await?
            .unwrap_or(crate::auth::DEFAULT_TENANT_ID)
    } else if let Some(apid) = approval_id {
        sqlx::query_scalar(
            r#"SELECT COALESCE(al.tenant_id, s.tenant_id)
               FROM approvals ap
               JOIN agent_runs r ON r.id = ap.run_id
               LEFT JOIN allocations al ON al.id = r.allocation_id
               LEFT JOIN shipments s ON s.id = r.shipment_id
               WHERE ap.id = $1"#,
        )
        .bind(apid)
        .fetch_optional(&state.db)
        .await?
        .unwrap_or(crate::auth::DEFAULT_TENANT_ID)
    } else {
        crate::auth::DEFAULT_TENANT_ID
    };

    let inserted: Option<(Uuid,)> = sqlx::query_as(
        r#"INSERT INTO transactions (approval_id, contract_id, shipment_id, tenant_id, kind, order_id, amount_idr, status)
           VALUES ($1,$2,$3,$4,$5,$6,$7,'CREATED')
           ON CONFLICT (order_id) DO NOTHING
           RETURNING id"#,
    )
    .bind(approval_id)
    .bind(contract_id)
    .bind(shipment_id)
    .bind(resolved_tenant_id)
    .bind(kind)
    .bind(&order_id)
    .bind(amount)
    .fetch_optional(&state.db)
    .await?;

    let simulated = state.config.midtrans_server_key.is_none();
    let redirect_url = if simulated {
        format!("/?bayar={order_id}")
    } else {
        match midtrans_snap(&state, &order_id, amount).await {
            Ok(url) => url,
            Err(err) => {
                tracing::warn!(%err, "Midtrans gagal; memakai pembayaran SIMULASI");
                format!("/?bayar={order_id}")
            }
        }
    };
    let simulated = simulated || redirect_url.starts_with("/?");

    if inserted.is_some() {
        sqlx::query(
            "UPDATE transactions SET status = 'PENDING', redirect_url = $2 WHERE order_id = $1",
        )
        .bind(&order_id)
        .bind(&redirect_url)
        .execute(&state.db)
        .await?;
    }

    let (status,): (String,) =
        sqlx::query_as("SELECT status::text FROM transactions WHERE order_id = $1")
            .bind(&order_id)
            .fetch_one(&state.db)
            .await?;

    Ok(PaymentLink {
        order_id,
        kind: kind.to_string(),
        amount_idr: amount.to_string(),
        status,
        redirect_url,
        simulated,
    })
}

async fn midtrans_snap(
    state: &AppState,
    order_id: &str,
    amount: Decimal,
) -> anyhow::Result<String> {
    let key = state
        .config
        .midtrans_server_key
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("MIDTRANS_SERVER_KEY kosong"))?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()?;
    let body = json!({
        "transaction_details": {
            "order_id": order_id,
            "gross_amount": amount.round_dp(0).to_string()
        },
        "credit_card": { "secure": true }
    });
    let res: serde_json::Value = client
        .post(&state.config.midtrans_snap_url)
        .basic_auth(key, Some(""))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    res.get("redirect_url")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| anyhow::anyhow!("Midtrans tanpa redirect_url"))
}

/// Verify Midtrans `signature_key` = SHA512(order_id + status_code + gross_amount + server_key).
pub fn midtrans_signature_valid(
    server_key: &str,
    order_id: &str,
    status_code: &str,
    gross_amount: &str,
    signature: &str,
) -> bool {
    use sha2::{Digest, Sha512};
    let mut hasher = Sha512::new();
    hasher.update(format!("{order_id}{status_code}{gross_amount}{server_key}"));
    let expected = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    expected.eq_ignore_ascii_case(signature)
}

/// Idempotent settlement keyed by `order_id`. Only the first transition emits
/// `run.settled`; repeated webhooks are harmless.
pub async fn settle_order(
    state: Arc<AppState>,
    order_id: &str,
    status: &str,
    raw: serde_json::Value,
) -> Result<bool, AppError> {
    let status = match status {
        "SETTLEMENT" | "capture" | "settlement" => "SETTLEMENT",
        "DENY" | "deny" => "DENY",
        "CANCEL" | "cancel" => "CANCEL",
        "EXPIRE" | "expire" => "EXPIRE",
        _ => "PENDING",
    };

    let row: Option<(Uuid, Option<Uuid>, Option<Uuid>, String)> = sqlx::query_as(
        r#"SELECT t.id, t.approval_id, ap.run_id, t.status::text
           FROM transactions t
           LEFT JOIN approvals ap ON ap.id = t.approval_id
           WHERE t.order_id = $1"#,
    )
    .bind(order_id)
    .fetch_optional(&state.db)
    .await?;
    let Some((_, approval_id, run_id, current)) = row else {
        return Err(AppError::NotFound);
    };

    // Conditional update: a duplicate webhook changes zero rows.
    let updated = sqlx::query(
        r#"UPDATE transactions
           SET status = $2::payment_status, raw_notification = $3,
               settled_at = CASE WHEN $2 = 'SETTLEMENT' THEN now() ELSE settled_at END
           WHERE order_id = $1 AND status <> $2::payment_status"#,
    )
    .bind(order_id)
    .bind(status)
    .bind(&raw)
    .execute(&state.db)
    .await?
    .rows_affected();

    if updated == 0 {
        return Ok(false);
    }

    if status == "SETTLEMENT" {
        if let Some(run_id) = run_id {
            sqlx::query(
                "UPDATE agent_runs SET state = 'SETTLED', finished_at = now() WHERE id = $1",
            )
            .bind(run_id)
            .execute(&state.db)
            .await?;
        }
        if let Some(approval_id) = approval_id {
            let _ = sqlx::query(
                "UPDATE approvals SET status = 'APPROVED' WHERE id = $1 AND status = 'PENDING'",
            )
            .bind(approval_id)
            .execute(&state.db)
            .await;
        }

        let provider = raw
            .get("source")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("MIDTRANS");
        if let Some(run_id) = run_id {
            let _ = events::append(
                &state.db,
                state.redis.as_deref(),
                &state.events,
                run_id,
                "payment.settled",
                json!({
                    "order_id": order_id,
                    "amount_idr": raw.get("gross_amount").cloned().unwrap_or(serde_json::Value::Null),
                    "provider": provider,
                    "simulated": provider == "SIMULASI",
                }),
            )
            .await;
            let _ = events::append(
                &state.db,
                state.redis.as_deref(),
                &state.events,
                run_id,
                "run.settled",
                json!({"state": "SETTLED", "order_id": order_id}),
            )
            .await;
        }
    } else if matches!(status, "DENY" | "CANCEL" | "EXPIRE") && current != status {
        if let Some(run_id) = run_id {
            let _ = events::append(
                &state.db,
                state.redis.as_deref(),
                &state.events,
                run_id,
                "payment.failed",
                json!({"order_id": order_id, "status": status}),
            )
            .await;
        }
    }

    Ok(true)
}

/// Simulator endpoint helper: mark a pending order settled, labelled SIMULASI.
pub async fn simulate_settle(state: Arc<AppState>, order_id: &str) -> Result<bool, AppError> {
    settle_order(
        state,
        order_id,
        "SETTLEMENT",
        json!({
            "source": "SIMULASI",
            "status_code": "200",
            "settled_at": Utc::now(),
        }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midtrans_signature_is_sha512_of_concatenation() {
        use sha2::{Digest, Sha512};
        let raw = "ACO-1-candidate-v1".to_string() + "200" + "150000.00" + "server-key";
        let expected = Sha512::digest(raw.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        assert!(midtrans_signature_valid(
            "server-key",
            "ACO-1-candidate-v1",
            "200",
            "150000.00",
            &expected
        ));
        assert!(!midtrans_signature_valid(
            "server-key",
            "ACO-1-candidate-v1",
            "200",
            "150000.00",
            "deadbeef"
        ));
    }
}
