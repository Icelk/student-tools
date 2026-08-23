#![allow(clippy::unused_async, reason = "Poem OpenAPI requires async handlers")]

mod api;
mod context;
mod error;
mod models;

use std::sync::Arc;

use poem::endpoint::EmbeddedFilesEndpoint;
use poem::http::Method;
use poem::middleware::{Cors, SetHeader};
use poem::{Endpoint, EndpointExt as _, Route};
use poem_openapi::OpenApiService;
use rust_embed::Embed;

pub use context::{Config, Context};

/// The prerendered SvelteKit application, included in the backend executable.
#[derive(Embed)]
#[folder = "../frontend/build/"]
struct FrontendAssets;

/// Builds the standalone HTTP endpoint and runs database migrations.
pub async fn get_endpoint() -> color_eyre::Result<impl Endpoint> {
    let context = Arc::new(Context::new().await?);
    let allowed_origin = context.config.public_origin.clone();
    let api_path = format!("{}/api/v1", context.config.base_path);
    let public_api_path = format!("{}/api/v1", context.config.public_base_path);
    let frontend_path = if context.config.base_path.is_empty() {
        "/".to_owned()
    } else {
        context.config.base_path.clone()
    };
    let api = OpenApiService::new(
        api::Api {
            context: Arc::clone(&context),
        },
        "Budget Planner API",
        env!("CARGO_PKG_VERSION"),
    )
    .server(public_api_path);
    let docs = api.swagger_ui();
    let spec = api.spec_endpoint();

    let cors = Cors::new()
        .allow_origin(allowed_origin)
        .allow_method(Method::GET)
        .allow_method(Method::POST)
        .allow_method(Method::PATCH)
        .allow_method(Method::DELETE)
        .allow_header("content-type")
        .allow_credentials(true);

    Ok(Route::new()
        .nest(
            &api_path,
            api.data(context)
                .with(SetHeader::new().overriding("cache-control", "no-store")),
        )
        .nest(format!("{api_path}/docs"), docs)
        .nest(format!("{api_path}/openapi.json"), spec)
        .nest(
            frontend_path,
            EmbeddedFilesEndpoint::<FrontendAssets>::new(),
        )
        .with(cors))
}

pub fn openapi_spec() -> color_eyre::Result<String> {
    let context = Arc::new(Context::for_openapi()?);
    let api_path = format!("{}/api/v1", context.config.public_base_path);
    let api = OpenApiService::new(
        api::Api { context },
        "Budget Planner API",
        env!("CARGO_PKG_VERSION"),
    )
    .server(api_path);
    Ok(api.spec())
}
