use anyhow::{Context, Result};
use axum::{routing::get, Router};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpService,
};
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;

use rust_mcp_server::{
    client::WeatherClient,
    config::AppConfig,
    health::{checks::HealthState, health_handler, live_handler, ready_handler, startup_handler},
    lifecycle::shutdown_signal,
    observability::{correlation_id_layer, init_metrics, init_tracing, metrics_handler},
    prompt::PromptProvider,
    resource::ResourceProvider,
    tool::WeatherTools,
};

#[tokio::main]
async fn main() -> Result<()> {
    // Load configuration
    let config = AppConfig::load().context("failed to load configuration")?;

    // Initialize observability
    let _tracer_provider =
        init_tracing(&config.observability).context("failed to initialize tracing")?;
    init_metrics(&config.observability).context("failed to initialize metrics")?;

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "starting rust-mcp-server"
    );

    // Create weather client
    let weather_client =
        Arc::new(WeatherClient::new(&config.weather).context("failed to create weather client")?);

    // Create MCP service components
    let weather_tools = WeatherTools::new(weather_client.clone());
    let _resource_provider = ResourceProvider::new(config.server.port);
    let _prompt_provider = PromptProvider::new();

    // Create streamable HTTP MCP service
    let weather_tools_clone = weather_tools.clone();
    let streamable_http = StreamableHttpService::new(
        move || Ok(weather_tools_clone.clone()),
        LocalSessionManager::default().into(),
        Default::default(),
    );

    // Health check state
    let health_state = HealthState {
        weather_client: weather_client.clone(),
    };

    // Build Axum router
    let app = Router::new()
        .nest_service("/mcp", streamable_http)
        .route("/health", get(health_handler))
        .route("/health/live", get(live_handler))
        .route("/health/ready", get(ready_handler))
        .route("/health/started", get(startup_handler))
        .route("/metrics", get(metrics_handler))
        .layer(correlation_id_layer())
        .layer(TraceLayer::new_for_http())
        .with_state(health_state);

    // Bind listener
    let address = config.server.address();
    let listener = TcpListener::bind(&address)
        .await
        .context(format!("failed to bind to {}", address))?;

    tracing::info!(address = %address, "server listening");

    // Start server with graceful shutdown
    let shutdown_timeout = config.shutdown.timeout();

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!(timeout_secs = %shutdown_timeout.as_secs(), "starting graceful shutdown");
            // Give connections time to close gracefully, then force exit
            tokio::spawn(async move {
                tokio::time::sleep(shutdown_timeout).await;
                tracing::warn!("shutdown timeout exceeded, forcing exit");
                std::process::exit(0);
            });
        })
        .await
        .context("server error")?;

    tracing::info!("server shutdown complete");
    Ok(())
}
