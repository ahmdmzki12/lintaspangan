use axum::extract::{Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::sync::Arc;

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct HubQuery {
    pub is_market: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct HubRow {
    pub id: i16,
    pub code: String,
    pub name: String,
    pub city: String,
    pub kind: String,
    pub is_market: bool,
    pub lat: f64,
    pub lon: f64,
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HubQuery>,
) -> Result<Json<Vec<HubRow>>, AppError> {
    let rows = sqlx::query_as::<_, HubRow>(
        r#"SELECT id, code, name, city, kind, is_market, lat, lon
           FROM hubs
           WHERE ($1::bool IS NULL OR is_market = $1)
           ORDER BY city"#,
    )
    .bind(q.is_market)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}
