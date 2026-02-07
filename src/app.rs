//! Application setup and server configuration.

use anyhow::{Context, Result};
use axum::{
    Router,
    http::{HeaderValue, Method},
    routing::get,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpService, session::local::LocalSessionManager,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::{
    client::WeatherClient,
    config::AppConfig,
    health::{checks::HealthState, health_handler, live_handler, ready_handler, startup_handler},
    lifecycle::shutdown_signal,
    observability::{correlation_id_layer, init_metrics, init_tracing, metrics_handler},
    tool::WeatherTools,
};

/// Application state shared across the server.
pub struct App {
    config: AppConfig,
    weather_client: Arc<WeatherClient>,
}

impl App {
    /// Create a new application instance.
    pub fn new(config: AppConfig) -> Result<Self> {
        let weather_client = Arc::new(
            WeatherClient::new(&config.weather).context("failed to create weather client")?,
        );

        Ok(Self {
            config,
            weather_client,
        })
    }

    /// Build the Axum router with all routes and middleware.
    pub fn router(&self) -> Router {
        let weather_tools = WeatherTools::new(self.weather_client.clone(), self.config.server.port);

        let weather_tools_clone = weather_tools.clone();
        let streamable_http = StreamableHttpService::new(
            move || Ok(weather_tools_clone.clone()),
            LocalSessionManager::default().into(),
            Default::default(),
        );

        let health_state = HealthState {
            weather_client: self.weather_client.clone(),
        };

        let cors = if self.config.server.cors_origins == "*" {
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                .allow_headers(Any)
        } else {
            let origins: Vec<HeaderValue> = self
                .config
                .server
                .cors_origins
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
                .allow_headers(Any)
        };

        Router::new()
            .nest_service("/mcp", streamable_http)
            .route("/health", get(health_handler))
            .route("/health/live", get(live_handler))
            .route("/health/ready", get(ready_handler))
            .route("/health/started", get(startup_handler))
            .route("/metrics", get(metrics_handler))
            .layer(cors)
            .layer(correlation_id_layer())
            .layer(TraceLayer::new_for_http())
            .with_state(health_state)
    }

    /// Get the server address.
    pub fn address(&self) -> String {
        self.config.server.address()
    }

    /// Get the shutdown timeout.
    pub fn shutdown_timeout(&self) -> Duration {
        self.config.shutdown.timeout()
    }
}

/// Initialize observability (tracing and metrics).
///
/// Returns the tracer provider which must be kept alive for the program lifetime
/// to ensure OTLP spans are exported.
pub fn init_observability(config: &AppConfig) -> Result<OtelGuard> {
    let tracer_provider =
        init_tracing(&config.observability).context("failed to initialize tracing")?;
    init_metrics(&config.observability).context("failed to initialize metrics")?;
    Ok(OtelGuard(tracer_provider))
}

/// Keeps the `SdkTracerProvider` alive so the OTLP export pipeline stays open.
/// Drop flushes pending spans.
pub struct OtelGuard(#[allow(dead_code)] Option<opentelemetry_sdk::trace::SdkTracerProvider>);

/// Run the server with graceful shutdown.
pub async fn run(app: App) -> Result<()> {
    let address = app.address();
    let shutdown_timeout = app.shutdown_timeout();
    let router = app.router();

    let listener = TcpListener::bind(&address)
        .await
        .context(format!("failed to bind to {}", address))?;

    tracing::info!(address = %address, "server listening");

    axum::serve(listener, router)
        .with_graceful_shutdown(graceful_shutdown(shutdown_timeout))
        .await
        .context("server error")?;

    tracing::info!("server shutdown complete");
    Ok(())
}

async fn graceful_shutdown(timeout: Duration) {
    shutdown_signal().await;
    tracing::info!(timeout_secs = %timeout.as_secs(), "starting graceful shutdown");

    tokio::spawn(async move {
        tokio::time::sleep(timeout).await;
        tracing::error!("shutdown timeout exceeded, forcing exit");
        eprintln!("shutdown timeout exceeded, forcing exit");
        std::process::exit(1);
    });
}
