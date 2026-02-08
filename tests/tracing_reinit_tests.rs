//! Tests that init_tracing fails on re-initialization.
//! Separate binary to get a clean global subscriber state.

use rust_mcp_server::config::ObservabilityConfig;
use rust_mcp_server::observability::init_tracing;

fn make_config() -> ObservabilityConfig {
    ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "http://localhost:4317".into(),
        metrics_enabled: false,
        log_level: "info".into(),
        log_format: "json".into(),
    }
}

#[test]
fn init_tracing_twice_returns_error() {
    let first = init_tracing(&make_config());
    assert!(first.is_ok(), "first init_tracing should succeed");

    let second = init_tracing(&make_config());
    assert!(
        second.is_err(),
        "second init_tracing should fail: subscriber already set"
    );
}
