//! Tests init_tracing with JSON format.
//! This test file is a separate binary so it gets its own global subscriber.

use rust_mcp_server::config::ObservabilityConfig;
use rust_mcp_server::observability::init_tracing;

#[test]
fn init_tracing_json_format_without_otel() {
    let config = ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "http://localhost:4317".into(),
        metrics_enabled: false,
        log_level: "info".into(),
        log_format: "json".into(),
    };

    let result = init_tracing(&config);
    assert!(result.is_ok());

    let provider = result.unwrap();
    assert!(
        provider.is_none(),
        "no tracer provider when OTEL is disabled"
    );
}
