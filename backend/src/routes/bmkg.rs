use std::sync::Arc;

use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::providers::bmkg;
use crate::state::AppState;

fn live(state: &AppState) -> Result<(), AppError> {
    if state.config.bmkg_live {
        Ok(())
    } else {
        Err(AppError::Unavailable(
            "BMKG live dimatikan; set BMKG_LIVE=true untuk mengaktifkan".into(),
        ))
    }
}

#[derive(Debug, Deserialize)]
pub struct HubQuery {
    pub hub: Option<String>,
}

/// GET /api/bmkg/forecast?hub=JKT — 3-day village forecast for a seeded hub.
pub async fn forecast(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HubQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    live(&state)?;
    let code = query.hub.unwrap_or_else(|| "JKT".into());
    let (city, lat, lon, adm4): (String, f64, f64, Option<String>) =
        sqlx::query_as("SELECT city, lat, lon, adm4 FROM hubs WHERE code = $1")
            .bind(&code)
            .fetch_optional(&state.db)
            .await?
            .ok_or(AppError::NotFound)?;
    let adm4 = adm4.ok_or_else(|| {
        AppError::Unavailable(format!("hub {code} belum memiliki kode adm4 BMKG"))
    })?;
    let data = bmkg::forecast(&state, &adm4)
        .await
        .map_err(|e| AppError::Unavailable(e.to_string()))?;
    Ok(Json(json!({
        "hub": code,
        "hub_city": city,
        "hub_lat": lat,
        "hub_lon": lon,
        "source": "BMKG",
        "attribution": "Badan Meteorologi, Klimatologi, dan Geofisika (BMKG)",
        "data": data,
    })))
}

/// GET /api/bmkg/quake — latest M5+ earthquake from BMKG.
pub async fn quake(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    live(&state)?;
    let report = bmkg::latest_quake(&state)
        .await
        .map_err(|e| AppError::Unavailable(e.to_string()))?;
    Ok(Json(json!({
        "source": "BMKG",
        "attribution": "Badan Meteorologi, Klimatologi, dan Geofisika (BMKG)",
        "data": report,
    })))
}

/// GET /api/bmkg/wave-warnings — marine high-wave warnings per region.
pub async fn wave_warnings(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    live(&state)?;
    let data = bmkg::wave_warnings(&state)
        .await
        .map_err(|e| AppError::Unavailable(e.to_string()))?;
    Ok(Json(json!({
        "source": "BMKG",
        "attribution": "Badan Meteorologi, Klimatologi, dan Geofisika (BMKG)",
        "data": data,
    })))
}
