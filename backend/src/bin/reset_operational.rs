use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL")?;
    let db = PgPoolOptions::new()
        .max_connections(3)
        .connect(&url)
        .await?;

    let tables = [
        "outbox",
        "notifications",
        "transactions",
        "contracts",
        "used_tokens",
        "approvals",
        "options",
        "tool_calls",
        "agent_events",
        "agent_runs",
        "weather_snapshots",
        "shipments",
        "candidate_buyer_allocations",
        "allocation_candidates",
        "allocations",
        "demo_injections",
    ];

    for table in tables {
        let exists: (Option<String>,) =
            sqlx::query_as(&format!("SELECT to_regclass('public.{table}')::text"))
                .fetch_one(&db)
                .await?;
        if exists.0.is_none() {
            continue;
        }
        let sql = format!("DELETE FROM {table}");
        let res = sqlx::query(&sql).execute(&db).await?;
        println!("{table}: {} baris dihapus", res.rows_affected());
    }

    let hubs: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM hubs")
        .fetch_one(&db)
        .await?;
    let commodities: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM commodities")
        .fetch_one(&db)
        .await?;
    let prices: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM regional_market_prices")
        .fetch_one(&db)
        .await?;
    let buyers: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM buyers")
        .fetch_one(&db)
        .await?;
    println!(
        "referensi aktif: {} hub, {} komoditas, {} harga pasar, {} pembeli",
        hubs.0, commodities.0, prices.0, buyers.0
    );
    Ok(())
}
