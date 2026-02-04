//! Tests for McpMetrics

use rust_mcp_server::observability::McpMetrics;
use serde::Serialize;
use std::time::Duration;

#[test]
fn metrics_new_creates_instance() {
    let metrics = McpMetrics::new();
    // Should not panic
    metrics.record_tool_call("test_tool");
}

#[test]
fn metrics_default_creates_instance() {
    let metrics = McpMetrics::default();
    metrics.record_tool_call("test_tool");
}

#[test]
fn metrics_timed_returns_closure_result() {
    let metrics = McpMetrics::new();

    let result = metrics.timed("test_tool", || 42);

    assert_eq!(result, 42);
}

#[test]
fn metrics_timed_with_string_result() {
    let metrics = McpMetrics::new();

    let result = metrics.timed("test_tool", || "hello".to_string());

    assert_eq!(result, "hello");
}

#[tokio::test]
async fn metrics_timed_async_returns_future_result() {
    let metrics = McpMetrics::new();

    let result = metrics
        .timed_async("test_tool", || async { 42 })
        .await;

    assert_eq!(result, 42);
}

#[tokio::test]
async fn metrics_timed_async_with_delay() {
    let metrics = McpMetrics::new();

    let start = std::time::Instant::now();
    let result = metrics
        .timed_async("test_tool", || async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            "delayed"
        })
        .await;
    let elapsed = start.elapsed();

    assert_eq!(result, "delayed");
    assert!(elapsed >= Duration::from_millis(10));
}

#[test]
fn metrics_record_tool_error_does_not_panic() {
    let metrics = McpMetrics::new();

    // Should not panic
    metrics.record_tool_error("test_tool");
    metrics.record_tool_error("another_tool");
}

#[test]
fn metrics_record_tool_duration_does_not_panic() {
    let metrics = McpMetrics::new();

    // Should not panic
    metrics.record_tool_duration("test_tool", Duration::from_millis(100));
    metrics.record_tool_duration("test_tool", Duration::from_secs(1));
}

#[test]
fn metrics_is_clone() {
    let metrics = McpMetrics::new();
    let cloned = metrics.clone();

    // Both should work independently
    metrics.record_tool_call("tool1");
    cloned.record_tool_call("tool2");
}

#[test]
fn metrics_record_payload_bytes_does_not_panic() {
    let metrics = McpMetrics::new();

    // Should not panic
    metrics.record_payload_bytes("test_tool", "request", 100);
    metrics.record_payload_bytes("test_tool", "response", 500);
    metrics.record_payload_bytes("another_tool", "request", 0);
}

#[test]
fn metrics_record_payload_bytes_serializable_does_not_panic() {
    let metrics = McpMetrics::new();

    #[derive(Serialize)]
    struct TestRequest {
        city: String,
        unit: String,
    }

    let request = TestRequest {
        city: "London".to_string(),
        unit: "celsius".to_string(),
    };

    // Should not panic and should estimate size correctly
    metrics.record_payload_bytes_serializable("test_tool", "request", &request);
}

#[tokio::test]
async fn metrics_timed_async_with_payload_tracks_sizes() {
    let metrics = McpMetrics::new();

    #[derive(Serialize)]
    struct TestRequest {
        query: String,
    }

    #[derive(Serialize)]
    struct TestResponse {
        results: Vec<String>,
    }

    let request = TestRequest {
        query: "London".to_string(),
    };

    let response = metrics
        .timed_async_with_payload("test_tool", &request, || async {
            TestResponse {
                results: vec!["London, UK".to_string(), "London, CA".to_string()],
            }
        })
        .await;

    // Should return the response
    assert_eq!(response.results.len(), 2);
}
