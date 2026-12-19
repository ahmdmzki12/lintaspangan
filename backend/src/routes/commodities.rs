use axum::extract::State;
use axum::Json;
use serde::Serialize;
use sqlx::FromRow;
use std::sync::Arc;

use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Serialize, FromRow)]
pub struct CommodityRow {
    pub id: i16,
    pub name: String,
    pub class: String,
    pub requires_cold_chain: bool,
    pub target_temp_c: rust_decimal::Decimal,
    pub shelf_life_ref_h: rust_decimal::Decimal,
    pub q10: rust_decimal::Decimal,
    pub q_full_h: rust_decimal::Decimal,
    pub critical_threshold_h: rust_decimal::Decimal,
    pub min_arrival_shelf_h: rust_decimal::Decimal,
    pub max_transit_h: rust_decimal::Decimal,
    pub shrink_rate_per_h: rust_decimal::Decimal,
    pub reference_price_per_kg: rust_decimal::Decimal,
    pub handling_per_kg: rust_decimal::Decimal,
}

pub async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<CommodityRow>>, AppError> {
    let rows = sqlx::query_as::<_, CommodityRow>(
        r#"SELECT id, name, class::text AS class, requires_cold_chain,
                  target_temp_c, shelf_life_ref_h, q10, q_full_h,
                  critical_threshold_h, min_arrival_shelf_h, max_transit_h,
                  shrink_rate_per_h, reference_price_per_kg, handling_per_kg
           FROM commodities ORDER BY id"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}
