use sqlx::postgres::PgPoolOptions;

/// Apply the embedded migrations without needing `sqlx-cli`.
///
/// `cargo run --bin migrate` is safe to re-run: SQLx records applied versions
/// in `_sqlx_migrations` and skips them.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL")?;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    println!("migrasi selesai");
    Ok(())
}
