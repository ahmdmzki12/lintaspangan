use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;

/// WhatsApp messages are capped at 600 characters in PRD §7.5. The link keeps
/// the one-time approval token; the body never contains a private key.
pub const MAX_WA_CHARS: usize = 600;

pub struct WaSummary {
    pub body: String,
    pub link: String,
}

pub fn build_wa_summary(
    base_url: &str,
    token: &str,
    title: &str,
    city: &str,
    net_margin_idr: Decimal,
    qty_kg: Decimal,
    commodity: &str,
) -> WaSummary {
    let link = format!("{}/a/{token}", base_url.trim_end_matches('/'));
    let mut body = format!(
        "{title}\n{commodity} {qty} kg → {city}\nUntung bersih: Rp {margin}\nSetujui: {link}",
        qty = qty_kg.round_dp(0),
        margin = net_margin_idr.round_dp(0),
    );
    if body.chars().count() > MAX_WA_CHARS {
        body = body.chars().take(MAX_WA_CHARS.saturating_sub(1)).collect();
        body.push('…');
    }
    WaSummary { body, link }
}

/// Persist the outbound message so the in-app WhatsApp simulator can show it.
pub async fn record(
    state: &AppState,
    approval_id: Uuid,
    to_addr: &str,
    body: &str,
    status: &str,
) -> Result<Uuid, AppError> {
    let id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO notifications (approval_id, channel, to_addr, body, status)
           VALUES ($1,'WHATSAPP',$2,$3,$4) RETURNING id"#,
    )
    .bind(approval_id)
    .bind(to_addr)
    .bind(body)
    .bind(status)
    .fetch_one(&state.db)
    .await?;
    Ok(id)
}

/// Sends through the WhatsApp Cloud API when `WA_ACCESS_TOKEN` and
/// `WA_PHONE_NUMBER_ID` are set; otherwise records SIMULASI for the in-app
/// simulator. A failed real send is recorded as FAILED, never as delivered.
pub async fn send_or_simulate(
    state: &AppState,
    approval_id: Uuid,
    to_addr: &str,
    body: &str,
) -> Result<Uuid, AppError> {
    let status = match (
        state.config.wa_access_token.as_deref(),
        state.config.wa_phone_number_id.as_deref(),
    ) {
        (Some(token), Some(phone_id)) => match send_cloud(token, phone_id, to_addr, body).await {
            Ok(()) => "SENT",
            Err(err) => {
                tracing::warn!(%err, "kirim WhatsApp Cloud gagal");
                "FAILED"
            }
        },
        _ => "SIMULASI",
    };
    record(state, approval_id, to_addr, body, status).await
}

async fn send_cloud(token: &str, phone_id: &str, to: &str, body: &str) -> anyhow::Result<()> {
    let to: String = to.chars().filter(char::is_ascii_digit).collect();
    let res = reqwest::Client::new()
        .post(format!(
            "https://graph.facebook.com/v21.0/{phone_id}/messages"
        ))
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(10))
        .json(&json!({
            "messaging_product": "whatsapp",
            "to": to,
            "type": "text",
            "text": { "preview_url": true, "body": body },
        }))
        .send()
        .await?;
    if !res.status().is_success() {
        anyhow::bail!(
            "HTTP {}: {}",
            res.status(),
            res.text().await.unwrap_or_default()
        );
    }
    Ok(())
}

pub fn wa_event_payload(id: Uuid, to_addr: &str, body: &str, status: &str) -> serde_json::Value {
    json!({
        "notification_id": id,
        "channel": "WHATSAPP",
        "to": to_addr,
        "body": body,
        "status": status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn summary_contains_link_and_stays_under_cap() {
        let s = build_wa_summary(
            "http://localhost:5173",
            "abc.def",
            "Persetujuan alokasi",
            "Surabaya",
            dec!(54878504),
            dec!(2000),
            "Cabai rawit merah",
        );
        assert!(s.body.contains("http://localhost:5173/a/abc.def"));
        assert!(s.body.chars().count() <= MAX_WA_CHARS);
        assert!(s.body.contains("Surabaya"));
    }
}
