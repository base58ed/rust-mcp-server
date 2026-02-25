//! Tests for correlation ID middleware

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    response::IntoResponse,
    routing::get,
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
        .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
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

    // Empty string should trigger generation of a new ID
    let correlation_id = response
        .headers()
        .get("X-Correlation-ID")
        .expect("should have correlation ID header");

    // Generated IDs are 16 hex characters
    assert_eq!(correlation_id.len(), 16);
}

#[tokio::test]
async fn middleware_generates_unique_ids_per_request() {
    // Make multiple requests and collect correlation IDs
    let mut ids = Vec::new();

    for _ in 0..10 {
        let app_clone = create_test_app();
        let response = app_clone
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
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

// ==================== Edge Cases ====================

#[tokio::test]
async fn middleware_rejects_whitespace_only_correlation_id() {
    let app = create_test_app();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", "   ")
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

    // Whitespace fails validation, so a fresh 16-hex-char ID is generated
    assert_eq!(correlation_id.len(), 16);
    assert!(correlation_id
        .to_str()
        .unwrap()
        .chars()
        .all(|c| c.is_ascii_hexdigit()));
}

#[tokio::test]
async fn middleware_rejects_too_long_correlation_id() {
    let app = create_test_app();
    let long_id = "a".repeat(129); // exceeds 128-char limit

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", &long_id)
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

    // Too long — a fresh 16-hex-char ID is generated
    assert_eq!(correlation_id.len(), 16);
}

#[tokio::test]
async fn middleware_accepts_max_length_correlation_id() {
    let app = create_test_app();
    let max_id = "a".repeat(128); // exactly at limit

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", &max_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap(),
        max_id
    );
}

#[tokio::test]
async fn middleware_rejects_invalid_chars_in_correlation_id() {
    let app = create_test_app();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", "id with spaces!")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    // Invalid chars — a fresh 16-hex-char ID is generated
    let correlation_id = response
        .headers()
        .get("X-Correlation-ID")
        .expect("should have correlation ID header");
    assert_eq!(correlation_id.len(), 16);
}

#[tokio::test]
async fn middleware_handles_uuid_format_correlation_id() {
    let app = create_test_app();
    let uuid = "550e8400-e29b-41d4-a716-446655440000";

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", uuid)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap(),
        uuid
    );
}

#[tokio::test]
async fn middleware_handles_numeric_correlation_id() {
    let app = create_test_app();
    let numeric_id = "1234567890";

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", numeric_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap(),
        numeric_id
    );
}

#[tokio::test]
async fn middleware_handles_special_chars_correlation_id() {
    let app = create_test_app();
    let special_id = "req-123_abc.456";

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("X-Correlation-ID", special_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap(),
        special_id
    );
}

#[tokio::test]
async fn middleware_case_sensitive_header_name() {
    let app = create_test_app();
    let custom_id = "my-trace-id-lowercase";

    // HTTP headers are case-insensitive by spec
    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header("x-correlation-id", custom_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    // Should still find the header (case-insensitive lookup)
    let header = response
        .headers()
        .get("X-Correlation-ID")
        .or_else(|| response.headers().get("x-correlation-id"));
    assert!(header.is_some());
}

#[tokio::test]
async fn middleware_generated_ids_are_16_hex_chars() {
    for _ in 0..20 {
        let app = create_test_app();
        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        let id = response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        assert_eq!(id.len(), 16, "generated ID should be 16 chars: {}", id);
        assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()),
            "generated ID should be hex: {}",
            id
        );
    }
}
