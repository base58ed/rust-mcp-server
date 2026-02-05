//! Rust MCP Server entry point.

use anyhow::{Context, Result};
use rust_mcp_server::{App, AppConfig, init_observability, run};

#[tokio::main]
async fn main() -> Result<()> {
    let config = AppConfig::load().context("failed to load configuration")?;

    let _otel_guard = init_observability(&config)?;

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "starting rust-mcp-server"
    );

    let app = App::new(config)?;
    run(app).await
}
