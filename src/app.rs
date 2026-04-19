//! Application setup and server configuration.

use anyhow::{Context, Result};
use axum::{
    Router,
    http::{HeaderValue, Method},
    middleware,
    routing::get,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpService, session::local::LocalSessionManager,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

use crate::{
    client::WeatherClient,
    config::AppConfig,
    health::{checks::HealthState, health_handler, live_handler, ready_handler, startup_handler},
    lifecycle::shutdown_signal,
    observability::{auth, correlation_id_layer, init_metrics, init_tracing, metrics_handler},
    tool::WeatherTools,
};

/// Maximum request body size: 1 MiB.
const MAX_BODY_SIZE: usize = 1024 * 1024;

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
            let origins = parse_cors_origins(&self.config.server.cors_origins);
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
            .layer(RequestBodyLimitLayer::new(MAX_BODY_SIZE))
            .layer(cors)
            .layer(middleware::from_fn(auth::auth_middleware))
            .layer(auth::auth_extension(&self.config.auth))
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
/// Returns an `OtelGuard` that must be kept alive for the program's lifetime.
/// Dropping it flushes any pending OTLP spans and shuts down the exporter.
/// If `otel_enabled == false`, the guard is a no-op.
pub fn init_observability(config: &AppConfig) -> Result<OtelGuard> {
    let tracer_provider =
        init_tracing(&config.observability).context("failed to initialize tracing")?;
    init_metrics(&config.observability).context("failed to initialize metrics")?;
    Ok(OtelGuard(tracer_provider))
}

/// Flushes and shuts down the OpenTelemetry tracer provider on drop.
///
/// Keep this alive for the program's lifetime; it holds the `SdkTracerProvider`
/// so the batch-export pipeline stays open. Its `Drop` impl calls
/// `provider.shutdown()` to flush pending spans and tear down the exporter.
pub struct OtelGuard(Option<opentelemetry_sdk::trace::SdkTracerProvider>);

impl Drop for OtelGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.0.as_ref() {
            // eprintln! because the tracing subscriber may already be torn down.
            if let Err(e) = provider.shutdown() {
                eprintln!("otel tracer provider shutdown failed: {e}");
            }
        }
    }
}

/// Parse a comma-separated CORS origin list.
///
/// Empty entries are silently skipped (from `,,` or trailing commas).
/// Entries that fail to parse as `HeaderValue` are dropped with a `warn!`
/// log so operators can find typos (e.g., `"htps://app.com"`). If the
/// resulting allowlist is empty, emit a final `warn!` because no
/// cross-origin request will be allowed.
fn parse_cors_origins(raw: &str) -> Vec<HeaderValue> {
    let origins: Vec<HeaderValue> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| match s.parse::<HeaderValue>() {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!(origin = s, error = %e, "ignoring invalid CORS origin");
                None
            }
        })
        .collect();

    if origins.is_empty() {
        tracing::warn!(
            "CORS origin list is empty after parsing; no cross-origin requests will be allowed"
        );
    }

    origins
}

/// Run the server with graceful shutdown.
///
/// Axum's `with_graceful_shutdown` is authoritative for the drain — it holds
/// connections until their in-flight responses complete, then returns. The
/// `shutdown_timeout` is a hard cap applied in parallel: whichever completes
/// first (clean drain or the timer) ends the server.
pub async fn run(app: App) -> Result<()> {
    let address = app.address();
    let shutdown_timeout = app.shutdown_timeout();
    let timeout_secs = shutdown_timeout.as_secs();

    let router = app.router();

    let listener = TcpListener::bind(&address)
        .await
        .context(format!("failed to bind to {}", address))?;

    tracing::info!(address = %address, "server listening");

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        shutdown_signal().await;
        tracing::info!(timeout_secs, "shutdown signal received, draining");
        let _ = shutdown_tx.send(());
    });

    tokio::select! {
        result = server => {
            result.context("server error")?;
            tracing::debug!("axum serve future completed");
            tracing::info!("server shutdown complete");
        }
        _ = async {
            let _ = shutdown_rx.await;
            tokio::time::sleep(shutdown_timeout).await;
        } => {
            tracing::warn!(timeout_secs, "drain timed out, forcing shutdown");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cors_origins_valid_list() {
        let origins = parse_cors_origins("https://a.com, https://b.com");
        assert_eq!(origins.len(), 2);
    }

    #[test]
    fn parse_cors_origins_drops_empty_entries() {
        let origins = parse_cors_origins("https://a.com,,https://b.com,");
        assert_eq!(origins.len(), 2);
    }

    #[test]
    fn parse_cors_origins_drops_invalid_entries() {
        // Newline is invalid inside a HeaderValue.
        let origins = parse_cors_origins("https://good.com, bad\nvalue, https://also-good.com");
        assert_eq!(origins.len(), 2);
    }

    #[test]
    fn parse_cors_origins_empty_string_returns_empty() {
        assert!(parse_cors_origins("").is_empty());
    }

    #[test]
    fn parse_cors_origins_whitespace_only_returns_empty() {
        assert!(parse_cors_origins("   ,  ,   ").is_empty());
    }

    #[test]
    fn parse_cors_origins_trims_surrounding_whitespace() {
        let origins = parse_cors_origins("  https://a.com  ");
        assert_eq!(origins.len(), 1);
    }
}
