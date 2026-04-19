//! Production-ready [Model Context Protocol][mcp] server template in Rust,
//! built on [axum] and the official [rmcp] crate.
//!
//! # What this template provides
//!
//! - **Resilient HTTP client** with exponential-backoff retry and a
//!   configurable circuit breaker ([`common::CircuitBreaker`]).
//! - **Observability**: OpenTelemetry span export (OTLP/gRPC), Prometheus
//!   metrics, structured or compact logs, and a correlation-ID middleware.
//! - **Operational endpoints**: `/health`, `/health/live`, `/health/ready`,
//!   `/health/started`, `/metrics`.
//! - **Graceful shutdown** with configurable drain timeout.
//! - **Security defaults**: 1 MiB request-body limit, API-key redaction in
//!   `Debug`, strict correlation-ID validation.
//!
//! # Quick start
//!
//! ```no_run
//! # async fn example() -> anyhow::Result<()> {
//! use rust_mcp_server::{App, AppConfig, init_observability, run};
//!
//! let config = AppConfig::load()?;
//! let _guard = init_observability(&config)?;
//! let app = App::new(config)?;
//! run(app).await
//! # }
//! ```
//!
//! # Example domain
//!
//! The weather tools under [`client`] and [`tool`] are an example
//! demonstrating how to wire a real HTTP upstream through the retry +
//! circuit-breaker + observability stack. Replace them with your own
//! domain when you adapt the template.
//!
//! [mcp]: https://modelcontextprotocol.io
//! [axum]: https://docs.rs/axum
//! [rmcp]: https://docs.rs/rmcp

pub mod app;
pub mod client;
pub mod common;
pub mod config;
pub mod health;
pub mod lifecycle;
pub mod observability;
pub mod prompt;
pub mod resource;
pub mod tool;

// Framework-level re-exports for the common starting points.
// Example-domain types (WeatherClient, WeatherTools) are reached via
// their module paths so swapping the example is a module-level change,
// not a public-API break.
pub use app::{App, OtelGuard, init_observability, run};
pub use config::{AppConfig, AuthConfig};
