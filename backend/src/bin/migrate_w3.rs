use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL")?;
    let db = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await?;
    sqlx::raw_sql(include_str!("../../migrations/0002_w3.sql"))
        .execute(&db)
        .await?;
    println!("migrasi 0002_w3 diterapkan");
    Ok(())
}
