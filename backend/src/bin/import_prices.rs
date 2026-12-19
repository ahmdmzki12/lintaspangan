use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;

#[derive(Deserialize)]
struct Snapshot {
    period_date: NaiveDate,
    commodities: HashMap<String, SnapshotCommodity>,
}

#[derive(Deserialize)]
struct SnapshotCommodity {
    prices: HashMap<String, SnapshotCell>,
}

#[derive(Deserialize)]
struct SnapshotCell {
    price_per_kg: String,
    provider: String,
    provider_commodity: String,
    #[serde(default)]
    proxy: bool,
}

/// Import the browser snapshot produced by `scripts/scrape-prices.mjs` into
/// `regional_market_prices` as SNAPSHOT rows, replacing the today's synthetic
/// rows for the same commodity/hub. Commodities without a public match keep
/// their SYNTHETIC_REF rows, so `/api/prices` exposes honest per-row sources.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/data/harga-live.json")
        });
    let raw = std::fs::read_to_string(&path)?;
    let snapshot: Snapshot = serde_json::from_str(&raw)?;

    let db = PgPoolOptions::new()
        .max_connections(3)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;

    let hubs: HashMap<String, i16> =
        sqlx::query_as::<_, (String, i16)>("SELECT code, id FROM hubs")
            .fetch_all(&db)
            .await?
            .into_iter()
            .collect();

    let mut tx = db.begin().await?;
    let mut count = 0usize;
    let mut missing_hubs = 0usize;

    for (commodity_key, commodity) in &snapshot.commodities {
        let commodity_id: i16 = commodity_key.parse()?;
        for (hub_code, cell) in &commodity.prices {
            let Some(&hub_id) = hubs.get(hub_code) else {
                missing_hubs += 1;
                continue;
            };
            let price = Decimal::from_str(&cell.price_per_kg)?;

            sqlx::query(
                r#"DELETE FROM regional_market_prices
                   WHERE commodity_id = $1 AND hub_id = $2 AND price_date = $3
                     AND source = 'SYNTHETIC_REF'"#,
            )
            .bind(commodity_id)
            .bind(hub_id)
            .bind(snapshot.period_date)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"INSERT INTO regional_market_prices
                     (commodity_id, hub_id, price_date, price_per_kg, source, raw)
                   VALUES ($1,$2,$3,$4,'SNAPSHOT',$5)
                   ON CONFLICT (commodity_id, hub_id, price_date, source)
                   DO UPDATE SET price_per_kg = EXCLUDED.price_per_kg,
                                 raw = EXCLUDED.raw,
                                 fetched_at = now()"#,
            )
            .bind(commodity_id)
            .bind(hub_id)
            .bind(snapshot.period_date)
            .bind(price)
            .bind(serde_json::json!({
                "provider": cell.provider,
                "provider_commodity": cell.provider_commodity,
                "proxy": cell.proxy,
            }))
            .execute(&mut *tx)
            .await?;
            count += 1;
        }
    }

    tx.commit().await?;
    println!(
        "import selesai: {count} harga SNAPSHOT untuk {} ({} hub tidak dikenal)",
        snapshot.period_date, missing_hubs
    );
    Ok(())
}
