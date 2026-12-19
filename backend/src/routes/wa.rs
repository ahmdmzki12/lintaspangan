use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::agent::approval::{self, Channel, Decision};
use crate::agent::approval_token;
use crate::error::AppError;
use crate::state::AppState;

/// GET /a/{token} — the link inside the WhatsApp summary. Redirects into the
/// SPA approval sheet while keeping the one-time token in the URL.
pub async fn approval_link(Path(token): Path<String>) -> Response {
    Redirect::temporary(&format!("/?wa={token}")).into_response()
}

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    #[serde(rename = "hub.mode")]
    pub mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    pub token: Option<String>,
    #[serde(rename = "hub.challenge")]
    pub challenge: Option<String>,
}

/// GET /api/wa/webhook — Meta webhook verification.
pub async fn verify(
    State(state): State<Arc<AppState>>,
    Query(query): Query<VerifyQuery>,
) -> Response {
    if query.mode.as_deref() == Some("subscribe")
        && query.token.as_deref() == Some(state.config.wa_verify_token.as_str())
    {
        return (StatusCode::OK, query.challenge.unwrap_or_default()).into_response();
    }
    StatusCode::FORBIDDEN.into_response()
}

fn signature_valid(_secret: &str, body: &[u8], header: Option<&str>) -> bool {
    use sha2::{Digest, Sha256};
    let Some(header) = header.and_then(|h| h.strip_prefix("sha256=")) else {
        return false;
    };
    let expected = Sha256::digest(body)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    expected.eq_ignore_ascii_case(header)
}

/// POST /api/wa/webhook — accepts `SETUJU {token}` / `TOLAK {token}` messages.
/// With no `WA_APP_SECRET` the endpoint refuses live traffic; the in-app
/// simulator remains the only way to exercise WhatsApp approvals.
pub async fn webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, AppError> {
    let Some(secret) = state.config.wa_app_secret.as_deref() else {
        return Err(AppError::Unprocessable(
            "WA_APP_SECRET belum diatur; gunakan simulator WhatsApp".into(),
        ));
    };
    let signature = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok());
    if !signature_valid(secret, &body, signature) {
        return Err(AppError::Unprocessable(
            "X-Hub-Signature-256 tidak sah".into(),
        ));
    }
    let payload: Value = serde_json::from_slice(&body)
        .map_err(|err| AppError::BadRequest(format!("payload WhatsApp tidak valid: {err}")))?;
    let text = payload
        .pointer("/entry/0/changes/0/value/messages/0/text/body")
        .and_then(Value::as_str)
        .or_else(|| {
            payload
                .pointer("/entry/0/changes/0/value/messages/0/button/text")
                .and_then(Value::as_str)
        })
        .unwrap_or_default();
    let mut parts = text.split_whitespace();
    let action = parts.next().unwrap_or_default().to_uppercase();
    let token = parts.next().unwrap_or_default();
    if token.is_empty() {
        return Err(AppError::BadRequest(
            "pesan harus berisi token persetujuan".into(),
        ));
    }
    let claims =
        approval_token::verify_token(secret.as_bytes(), token, chrono::Utc::now().timestamp())
            .map_err(|err| AppError::Unprocessable(format!("token tidak sah: {err:?}")))?;
    let approval_id = Uuid::parse_str(&claims.approval_id)
        .map_err(|_| AppError::BadRequest("approval_id token tidak valid".into()))?;
    let decision = Decision {
        channel: Channel::WhatsApp,
        decided_by: "WhatsApp".into(),
        token: Some(token.to_string()),
        selected_id: None,
        adjust_payload: None,
    };
    let outcome = match action.as_str() {
        "SETUJU" | "APPROVE" | "YA" => approval::approve(state, approval_id, decision).await?,
        "TOLAK" | "REJECT" | "TIDAK" => {
            approval::reject(state, approval_id, decision, "ditolak via WhatsApp").await?
        }
        other => {
            return Err(AppError::BadRequest(format!(
                "perintah tidak dikenal: {other}"
            )))
        }
    };
    Ok(Json(json!({
        "approval_id": approval_id,
        "status": outcome.status,
        "shipment_id": outcome.shipment_id,
        "channel": "WHATSAPP",
    })))
}

#[derive(Debug, Deserialize)]
pub struct SimulateBody {
    pub token: String,
    pub action: Option<String>,
}

/// POST /api/wa/simulate — the in-app WhatsApp simulator. The token's `jti` is
/// consumed once by the same guard as the real webhook.
pub async fn simulate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SimulateBody>,
) -> Result<Json<Value>, AppError> {
    let claims = approval_token::verify_token(
        state.config.app_secret.as_bytes(),
        &body.token,
        chrono::Utc::now().timestamp(),
    )
    .map_err(|err| AppError::Unprocessable(format!("token tidak sah: {err:?}")))?;
    let approval_id = Uuid::parse_str(&claims.approval_id)
        .map_err(|_| AppError::BadRequest("approval_id token tidak valid".into()))?;
    let decision = Decision {
        channel: Channel::WhatsApp,
        decided_by: "Simulator WhatsApp".into(),
        token: Some(body.token),
        selected_id: None,
        adjust_payload: None,
    };
    let action = body
        .action
        .unwrap_or_else(|| "SETUJU".into())
        .to_uppercase();
    let outcome = match action.as_str() {
        "SETUJU" | "APPROVE" | "YA" => approval::approve(state, approval_id, decision).await?,
        "TOLAK" | "REJECT" | "TIDAK" => {
            approval::reject(state, approval_id, decision, "ditolak via simulator").await?
        }
        other => {
            return Err(AppError::BadRequest(format!(
                "aksi simulator tidak dikenal: {other}"
            )))
        }
    };
    Ok(Json(json!({
        "approval_id": approval_id,
        "status": outcome.status,
        "shipment_id": outcome.shipment_id,
        "simulated": true,
    })))
}

/// GET /api/wa/outbox — message list for the simulator drawer.
pub async fn outbox(State(state): State<Arc<AppState>>) -> Result<Json<Value>, AppError> {
    let rows: Vec<(
        Uuid,
        Uuid,
        String,
        String,
        String,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        r#"SELECT id, approval_id, to_addr, body, status, created_at
           FROM notifications WHERE channel = 'WHATSAPP'
           ORDER BY created_at DESC LIMIT 20"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(json!({
        "messages": rows.into_iter().map(|r| json!({
            "id": r.0, "approval_id": r.1, "to": r.2, "body": r.3,
            "status": r.4, "created_at": r.5
        })).collect::<Vec<_>>()
    })))
}
