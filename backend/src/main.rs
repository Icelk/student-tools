use moella::config::CustomExtensions;

#[tokio::main]
async fn main() {
    let mut custom_extension = CustomExtensions::empty();
    custom_extension.insert("BudgetPlanner", budget_backend::backend);

    let sh = moella::run(&custom_extension).await;
    sh.wait().await;
}
