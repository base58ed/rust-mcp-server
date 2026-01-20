//! Tests for correlation ID middleware

use axum::{
    body::Body,
    http::{Request, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use tower::ServiceExt;

async fn echo_handler() -> impl IntoResponse {
    "OK"
}

fn create_test_app() -> Router {
    use rust_mcp_server::observability::correlation_id_layer;

    Router::new()
        .route("/test", get(echo_handler))
        .layer(correlation_id_layer())
}

#[tokio::test]
async fn middleware_generates_correlation_id_when_missing() {
    let app = create_test_app();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    // Should have generated a correlation ID
    let correlation_id = response
        .headers()
        .get("X-Correlation-ID")
        .expect("should have correlation ID header");

    // Generated IDs are 16 hex characters
    assert_eq!(correlation_id.len(), 16);
}

#[tokio::test]
async fn middleware_preserves_provided_correlation_id() {
    let app = create_test_app();
    let provided_id = "my-custom-trace-123";

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", provided_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let correlation_id = response
        .headers()
        .get("X-Correlation-ID")
        .expect("should have correlation ID header");

    assert_eq!(correlation_id.to_str().unwrap(), provided_id);
}

#[tokio::test]
async fn middleware_handles_empty_correlation_id() {
    let app = create_test_app();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", "")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    // Empty string is valid, should be preserved
    let correlation_id = response
        .headers()
        .get("X-Correlation-ID")
        .expect("should have correlation ID header");

    assert_eq!(correlation_id.to_str().unwrap(), "");
}

#[tokio::test]
async fn middleware_generates_unique_ids_per_request() {
    // Make multiple requests and collect correlation IDs
    let mut ids = Vec::new();

    for _ in 0..10 {
        let app_clone = create_test_app();
        let response = app_clone
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        let id = response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        ids.push(id);
    }

    // All IDs should be unique
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(ids.len(), unique.len());
}

#[test]
fn correlation_layer_is_clone() {
    use rust_mcp_server::observability::correlation_id_layer;

    let layer = correlation_id_layer();
    let _cloned = layer.clone();

    // Should compile - layer is Clone
}
