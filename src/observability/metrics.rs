use anyhow::{Context, Result};
use axum::response::IntoResponse;
use metrics::{counter, describe_counter, describe_histogram, histogram};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use serde::Serialize;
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
    describe_counter!("mcp_tool_calls_total", "Total number of MCP tool calls");
    describe_histogram!(
        "mcp_tool_duration_seconds",
        "Duration of MCP tool calls in seconds"
    );
    describe_counter!("mcp_tool_errors_total", "Total number of MCP tool errors");
    describe_counter!(
        "mcp_tool_payload_bytes_total",
        "Payload size in bytes (proxy for token consumption)"
    );
    describe_counter!("http_requests_total", "Total number of HTTP requests");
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

    /// Record payload size for token consumption estimation.
    /// Direction should be "request" or "response".
    pub fn record_payload_bytes(&self, tool: &str, direction: &str, bytes: u64) {
        counter!(
            "mcp_tool_payload_bytes_total",
            "tool" => tool.to_string(),
            "direction" => direction.to_string()
        )
        .increment(bytes);
    }

    /// Record payload size by serializing the value to JSON.
    /// Convenience wrapper for record_payload_bytes.
    pub fn record_payload_bytes_serializable<T: Serialize>(
        &self,
        tool: &str,
        direction: &str,
        value: &T,
    ) {
        let bytes = estimate_size(value);
        self.record_payload_bytes(tool, direction, bytes);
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

    /// Time an async operation with payload tracking for both request and response.
    /// Uses JSON serialization to estimate payload size (proxy for token consumption).
    pub async fn timed_async_with_payload<F, Fut, Req, Res>(
        &self,
        tool: &str,
        request: &Req,
        f: F,
    ) -> Res
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Res>,
        Req: Serialize,
        Res: Serialize,
    {
        // Record request payload size
        let request_size = estimate_size(request);
        self.record_payload_bytes(tool, "request", request_size);

        // Execute and time the operation
        self.record_tool_call(tool);
        let start = Instant::now();
        let result = f().await;
        self.record_tool_duration(tool, start.elapsed());

        // Record response payload size
        let response_size = estimate_size(&result);
        self.record_payload_bytes(tool, "response", response_size);

        result
    }
}

/// Estimate the JSON-serialized size without allocating the full string.
fn estimate_size<T: Serialize>(value: &T) -> u64 {
    struct CountingWriter(u64);

    impl std::io::Write for CountingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len() as u64;
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut writer = CountingWriter(0);
    match serde_json::to_writer(&mut writer, value) {
        Ok(()) => writer.0,
        Err(_) => 0,
    }
}

impl Default for McpMetrics {
    fn default() -> Self {
        Self::new()
    }
}
