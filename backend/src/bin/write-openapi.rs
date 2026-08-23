#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| color_eyre::eyre::eyre!("usage: write-openapi <output-path>"))?;
    std::fs::write(path, budget_backend::openapi_spec()?)?;
    Ok(())
}
