use poem::Server;
use poem::listener::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    if dotenvy::dotenv().is_err() {
        let _ = dotenvy::from_path(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env"));
    }
    color_eyre::install()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("budget_backend=info")),
        )
        .init();

    let bind_address = std::env::var("BIND_ADDRESS").unwrap_or_else(|_| "[::]:8080".to_owned());
    tracing::info!(%bind_address, "starting budget backend");
    Server::new(TcpListener::bind(bind_address))
        .run(budget_backend::get_endpoint().await?)
        .await?;
    Ok(())
}
