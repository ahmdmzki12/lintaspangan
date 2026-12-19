use std::cmp::Ordering;
use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::PgPool;

use crate::providers::price::{synthetic, PriceSource};

/// Ordered fallback chain from PRD §5.3 T1. Lower rank wins.
/// PIHPS is kept as a source label even though its per-region endpoint is
/// currently unstable; Bapanas fills the LIVE/SNAPSHOT roles in practice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProviderKind {
    Override,
    Live,
    Cache,
    Snapshot,
    SyntheticRef,
}

impl ProviderKind {
    pub fn source(self) -> PriceSource {
        match self {
            Self::Override => PriceSource::Override,
            Self::Live => PriceSource::Live,
            Self::Cache => PriceSource::Cache,
            Self::Snapshot => PriceSource::Snapshot,
            Self::SyntheticRef => PriceSource::SyntheticRef,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Override => "OVERRIDE",
            Self::Live => "LIVE",
            Self::Cache => "CACHE",
            Self::Snapshot => "SNAPSHOT",
            Self::SyntheticRef => "SINTETIS",
        }
    }

    pub fn from_source(source: &str) -> Self {
        match source {
            "OVERRIDE" => Self::Override,
            "LIVE" => Self::Live,
            "CACHE" => Self::Cache,
            "SNAPSHOT" => Self::Snapshot,
            _ => Self::SyntheticRef,
        }
    }
}

/// Maximum age before a public/derived quote is discarded (PRD §5.5 P7).
pub const MAX_AGE_SECONDS: i64 = 72 * 3600;
/// Deviation beyond ±40% is treated as an anomaly, not a trading signal.
pub fn anomaly_pct() -> Decimal {
    Decimal::new(40, 0)
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub kind: ProviderKind,
    pub price: Decimal,
    pub age_seconds: i64,
    pub provider: Option<String>,
    pub provider_commodity: Option<String>,
    pub proxy: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ResolvedPrice {
    pub hub_id: i16,
    pub hub_code: String,
    pub hub_city: String,
    pub price_per_kg: Decimal,
    pub source: PriceSource,
    pub provider_kind: ProviderKind,
    pub age_seconds: i64,
    pub provider: Option<String>,
    pub provider_commodity: Option<String>,
    pub proxy: bool,
    pub anomaly: bool,
}

/// Pure selection step so the fallback order is testable without a database.
///
/// * reject quotes older than 72 h,
/// * prefer override → live → cache → snapshot → synthetic,
/// * replace a quote that deviates more than 40% from the reference with the
///   deterministic synthetic reference and mark it as an anomaly.
pub fn choose_candidate(
    candidates: &[Candidate],
    reference: Decimal,
    fallback_price: Decimal,
    fallback_kind: ProviderKind,
) -> (Candidate, bool) {
    let mut usable: Vec<&Candidate> = candidates
        .iter()
        .filter(|c| c.age_seconds <= MAX_AGE_SECONDS)
        .collect();
    usable.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| b.price.cmp(&a.price))
            .then_with(|| a.age_seconds.cmp(&b.age_seconds))
    });

    let picked = usable.first().map(|c| (*c).clone()).unwrap_or(Candidate {
        kind: fallback_kind,
        price: fallback_price,
        age_seconds: 0,
        provider: None,
        provider_commodity: None,
        proxy: false,
    });

    let deviation = if reference > Decimal::ZERO {
        ((picked.price - reference).abs() / reference) * Decimal::from(100)
    } else {
        Decimal::ZERO
    };

    if deviation > anomaly_pct() && picked.kind != ProviderKind::Override {
        (
            Candidate {
                kind: fallback_kind,
                price: fallback_price,
                age_seconds: 0,
                provider: None,
                provider_commodity: None,
                proxy: false,
            },
            true,
        )
    } else {
        (picked, false)
    }
}

pub fn compare_priority(a: ProviderKind, b: ProviderKind) -> Ordering {
    a.cmp(&b)
}

struct DbRow {
    hub_id: i16,
    price: Decimal,
    source: String,
    price_date: NaiveDate,
    fetched_at: DateTime<Utc>,
    raw: Option<Value>,
}

/// Resolve one commodity for every active market hub, applying the PRD price
/// chain. Redis overrides are checked first; the database supplies the rest.
pub async fn resolve_prices(
    db: &PgPool,
    redis: Option<&fred::clients::RedisClient>,
    commodity_id: i16,
    origin_hub_code: Option<&str>,
) -> anyhow::Result<Vec<ResolvedPrice>> {
    use fred::interfaces::KeysInterface;

    let (reference,): (Decimal,) =
        sqlx::query_as("SELECT reference_price_per_kg FROM commodities WHERE id = $1")
            .bind(commodity_id)
            .fetch_one(db)
            .await?;

    let hubs: Vec<(i16, String, String)> = sqlx::query_as(
        "SELECT id, code, city FROM hubs WHERE is_market AND is_active ORDER BY city",
    )
    .fetch_all(db)
    .await?;

    let rows: Vec<DbRow> = sqlx::query_as::<
        _,
        (
            i16,
            Decimal,
            String,
            NaiveDate,
            DateTime<Utc>,
            Option<Value>,
        ),
    >(
        r#"SELECT p.hub_id, p.price_per_kg, p.source::text, p.price_date,
                  p.fetched_at, p.raw
           FROM regional_market_prices p
           JOIN hubs h ON h.id = p.hub_id
           WHERE p.commodity_id = $1
             AND p.price_date >= (CURRENT_DATE - INTERVAL '7 days')"#,
    )
    .bind(commodity_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(
        |(hub_id, price, source, price_date, fetched_at, raw)| DbRow {
            hub_id,
            price,
            source,
            price_date,
            fetched_at,
            raw,
        },
    )
    .collect();

    let now = Utc::now();
    let mut out = Vec::with_capacity(hubs.len());

    for (hub_id, hub_code, hub_city) in hubs {
        if origin_hub_code == Some(hub_code.as_str()) {
            continue;
        }

        let mut candidates = Vec::new();

        if let Some(redis) = redis {
            let key = format!("demo:override:price:{commodity_id}:{hub_code}");
            if let Ok(value) = redis.get::<Option<String>, _>(&key).await {
                if let Some(raw) = value.and_then(|v| Decimal::from_str(&v).ok()) {
                    candidates.push(Candidate {
                        kind: ProviderKind::Override,
                        price: raw,
                        age_seconds: 0,
                        provider: Some("OVERRIDE".into()),
                        provider_commodity: None,
                        proxy: false,
                    });
                }
            }
        }

        for row in rows.iter().filter(|r| r.hub_id == hub_id) {
            let age = match ProviderKind::from_source(&row.source) {
                ProviderKind::Override => 0,
                ProviderKind::Snapshot | ProviderKind::SyntheticRef => {
                    let midnight = row
                        .price_date
                        .and_hms_opt(0, 0, 0)
                        .expect("valid midnight")
                        .and_utc();
                    (now - midnight).num_seconds().max(0)
                }
                _ => (now - row.fetched_at).num_seconds().max(0),
            };
            let raw = row.raw.as_ref();
            candidates.push(Candidate {
                kind: ProviderKind::from_source(&row.source),
                price: row.price,
                age_seconds: age,
                provider: raw
                    .and_then(|v| v.get("provider"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                provider_commodity: raw
                    .and_then(|v| v.get("provider_commodity"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                proxy: raw
                    .and_then(|v| v.get("proxy"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            });
        }

        let fallback_price = synthetic::synthetic_price(reference, commodity_id, &hub_code);
        let (picked, anomaly) = choose_candidate(
            &candidates,
            reference,
            fallback_price,
            ProviderKind::SyntheticRef,
        );

        out.push(ResolvedPrice {
            hub_id,
            hub_code,
            hub_city,
            price_per_kg: picked.price,
            source: picked.kind.source(),
            provider_kind: picked.kind,
            age_seconds: picked.age_seconds,
            provider: picked.provider,
            provider_commodity: picked.provider_commodity,
            proxy: picked.proxy,
            anomaly,
        });
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn c(kind: ProviderKind, price: Decimal, age: i64) -> Candidate {
        Candidate {
            kind,
            price,
            age_seconds: age,
            provider: None,
            provider_commodity: None,
            proxy: false,
        }
    }

    #[test]
    fn priority_beats_price() {
        let rows = [
            c(ProviderKind::SyntheticRef, dec!(99000), 0),
            c(ProviderKind::Snapshot, dec!(62000), 3600),
            c(ProviderKind::Override, dec!(50000), 0),
        ];
        let (picked, anomaly) =
            choose_candidate(&rows, dec!(62000), dec!(60000), ProviderKind::SyntheticRef);
        assert_eq!(picked.kind, ProviderKind::Override);
        assert!(!anomaly);
    }

    #[test]
    fn stale_rows_are_discarded() {
        let rows = [c(ProviderKind::Snapshot, dec!(62000), MAX_AGE_SECONDS + 1)];
        let (picked, _) =
            choose_candidate(&rows, dec!(62000), dec!(61000), ProviderKind::SyntheticRef);
        assert_eq!(picked.kind, ProviderKind::SyntheticRef);
        assert_eq!(picked.price, dec!(61000));
    }

    #[test]
    fn anomaly_over_40_percent_falls_back() {
        let rows = [c(ProviderKind::Snapshot, dec!(100000), 60)];
        let (picked, anomaly) =
            choose_candidate(&rows, dec!(62000), dec!(61000), ProviderKind::SyntheticRef);
        assert!(anomaly);
        assert_eq!(picked.kind, ProviderKind::SyntheticRef);
        assert_eq!(picked.price, dec!(61000));
    }

    #[test]
    fn anomaly_within_band_is_kept() {
        let rows = [c(ProviderKind::Snapshot, dec!(78000), 60)];
        let (picked, anomaly) =
            choose_candidate(&rows, dec!(62000), dec!(61000), ProviderKind::SyntheticRef);
        assert!(!anomaly);
        assert_eq!(picked.price, dec!(78000));
    }

    #[test]
    fn source_labels_round_trip() {
        for kind in [
            ProviderKind::Override,
            ProviderKind::Live,
            ProviderKind::Cache,
            ProviderKind::Snapshot,
            ProviderKind::SyntheticRef,
        ] {
            assert_eq!(ProviderKind::from_source(kind.source().as_str()), kind);
        }
    }
}
