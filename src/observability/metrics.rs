use anyhow::{Context, Result};
use axum::response::IntoResponse;
use metrics::{counter, histogram, describe_counter, describe_histogram};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use std::sync::OnceLock;
use std::time::Instant;

use crate::config::ObservabilityConfig;

static PROMETHEUS_HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

pub fn init_metrics(config: &ObservabilityConfig) -> Result<()> {
    if !config.metrics_enabled {
        return Ok(());
    }

    let handle = PrometheusBuilder::new()
        .install_recorder()
        .context("failed to install Prometheus recorder")?;

    PROMETHEUS_HANDLE
        .set(handle)
        .map_err(|_| anyhow::anyhow!("metrics already initialized"))?;

    // Register metric descriptions
    describe_counter!(
        "mcp_tool_calls_total",
        "Total number of MCP tool calls"
    );
    describe_histogram!(
        "mcp_tool_duration_seconds",
        "Duration of MCP tool calls in seconds"
    );
    describe_counter!(
        "mcp_tool_errors_total",
        "Total number of MCP tool errors"
    );
    describe_counter!(
        "http_requests_total",
        "Total number of HTTP requests"
    );
    describe_histogram!(
        "http_request_duration_seconds",
        "HTTP request duration in seconds"
    );

    Ok(())
}

pub async fn metrics_handler() -> impl IntoResponse {
    match PROMETHEUS_HANDLE.get() {
        Some(handle) => handle.render(),
        None => "# Metrics not enabled\n".to_string(),
    }
}

#[derive(Clone)]
pub struct McpMetrics;

impl McpMetrics {
    pub fn new() -> Self {
        Self
    }

    pub fn record_tool_call(&self, tool: &str) {
        counter!("mcp_tool_calls_total", "tool" => tool.to_string()).increment(1);
    }

    pub fn record_tool_duration(&self, tool: &str, duration: std::time::Duration) {
        histogram!("mcp_tool_duration_seconds", "tool" => tool.to_string())
            .record(duration.as_secs_f64());
    }

    pub fn record_tool_error(&self, tool: &str) {
        counter!("mcp_tool_errors_total", "tool" => tool.to_string()).increment(1);
    }

    pub fn timed<F, R>(&self, tool: &str, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        self.record_tool_call(tool);
        let start = Instant::now();
        let result = f();
        self.record_tool_duration(tool, start.elapsed());
        result
    }

    pub async fn timed_async<F, Fut, R>(&self, tool: &str, f: F) -> R
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = R>,
    {
        self.record_tool_call(tool);
        let start = Instant::now();
        let result = f().await;
        self.record_tool_duration(tool, start.elapsed());
        result
    }
}

impl Default for McpMetrics {
    fn default() -> Self {
        Self::new()
    }
}
