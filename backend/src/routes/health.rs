use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use fred::interfaces::ClientLike;
use serde_json::json;
use std::sync::Arc;

use crate::state::AppState;

pub async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

pub async fn readyz(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    sqlx::query("SELECT 1")
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "postgres readiness failed");
            StatusCode::SERVICE_UNAVAILABLE
        })?;

    let redis_ok = match &state.redis {
        Some(redis) => {
            match tokio::time::timeout(std::time::Duration::from_secs(2), redis.ping::<String>())
                .await
            {
                Ok(Ok(_)) => true,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "redis readiness failed");
                    false
                }
                Err(_) => {
                    tracing::warn!("redis readiness timed out");
                    false
                }
            }
        }
        None => false,
    };

    Ok(Json(json!({
        "status": if redis_ok { "ready" } else { "degraded" },
        "postgres": true,
        "redis": redis_ok,
        "note": if redis_ok { serde_json::Value::Null } else { json!("HITL/SSE disabled until Redis is reachable") }
    })))
}
