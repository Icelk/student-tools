use color_eyre::eyre::Context as _;
use sqlx::postgres::PgPoolOptions;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    let _ = dotenvy::dotenv();
    color_eyre::install()?;
    let data = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("budget-data"));
    let accounts = std::env::args_os().nth(2).map(PathBuf::from);
    let db = PgPoolOptions::new()
        .connect(&std::env::var("DATABASE_URL").wrap_err("DATABASE_URL is not set")?)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let result = budget_backend::importer::import_legacy(&db, &data, accounts.as_deref()).await?;
    println!(
        "Imported {} users, {} items, and {} households.",
        result.users, result.items, result.households
    );
    Ok(())
}
