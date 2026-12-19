pub mod bapanas;
pub mod pihps;
pub mod prewarm;
pub mod resolver;
pub mod synthetic;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Where a price came from. Mirrors the `price_source` DB enum and the TS union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PriceSource {
    Live,
    Cache,
    Snapshot,
    SyntheticRef,
    Override,
}

impl PriceSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PriceSource::Live => "LIVE",
            PriceSource::Cache => "CACHE",
            PriceSource::Snapshot => "SNAPSHOT",
            PriceSource::SyntheticRef => "SYNTHETIC_REF",
            PriceSource::Override => "OVERRIDE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HubPrice {
    pub hub_code: String,
    #[serde(with = "rust_decimal::serde::str")]
    pub price_per_kg: Decimal,
    pub price_date: NaiveDate,
    pub source: PriceSource,
    pub age_seconds: i64,
    pub is_anomaly: bool,
}

/// Ordered fallback chain used by T1 `fetch_regional_commodity_prices`:
/// override → live → stale cache → snapshot (DB) → last-good → synthetic ref.
pub trait PriceProvider {
    fn name(&self) -> &'static str;
}
