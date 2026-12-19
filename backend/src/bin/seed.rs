use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL")?;
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await?;

    aco_backend::seed::seed_all(&db).await?;
    println!("seed selesai: hubs, commodities, sea_lanes, prices, buyers, vehicles, shipments");
    Ok(())
}
