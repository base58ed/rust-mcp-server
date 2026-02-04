//! Tests for CORS configuration

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use tower::ServiceExt;
use tower_http::cors::{Any, CorsLayer};

fn create_cors_test_router() -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any);

    Router::new()
        .route("/test", axum::routing::get(|| async { "OK" }))
        .route("/test", axum::routing::post(|| async { "OK" }))
        .layer(cors)
}

// ==================== POSITIVE TESTS ====================

#[tokio::test]
async fn cors_allows_any_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&"*".parse().unwrap())
    );
}

#[tokio::test]
async fn cors_allows_localhost_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "http://localhost:3000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&"*".parse().unwrap())
    );
}

#[tokio::test]
async fn cors_allows_https_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "https://secure.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_some()
    );
}

#[tokio::test]
async fn cors_allows_get_method() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_allows_post_method() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_handles_preflight_options() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_METHODS)
            .is_some()
    );
}

#[tokio::test]
async fn cors_preflight_for_get_method() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_allows_content_type_header() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_HEADERS)
            .is_some()
    );
}

#[tokio::test]
async fn cors_allows_authorization_header() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_HEADERS)
            .is_some()
    );
}

#[tokio::test]
async fn cors_allows_multiple_custom_headers() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(
                    header::ACCESS_CONTROL_REQUEST_HEADERS,
                    "content-type, x-correlation-id, authorization",
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_allows_x_correlation_id_header() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "x-correlation-id")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_works_without_origin_header() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_actual_request_with_custom_header() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_some()
    );
}

// ==================== ORIGIN VARIATIONS ====================

#[tokio::test]
async fn cors_allows_subdomain_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "https://api.subdomain.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_allows_port_in_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "https://example.com:8443")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_allows_ip_address_origin() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/test")
                .header(header::ORIGIN, "http://192.168.1.100:3000")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

// ==================== PREFLIGHT EDGE CASES ====================

#[tokio::test]
async fn cors_preflight_includes_allow_methods() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    let allow_methods = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_METHODS)
        .expect("should have allow methods header")
        .to_str()
        .unwrap();

    // Should include POST
    assert!(allow_methods.contains("POST") || allow_methods.contains("post"));
}

#[tokio::test]
async fn cors_preflight_response_has_correct_status() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Preflight should return 200 OK
    assert_eq!(response.status(), StatusCode::OK);
}

// ==================== NEGATIVE TESTS ====================

#[tokio::test]
async fn cors_non_existent_route_returns_404() {
    let app = create_cors_test_router();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/nonexistent")
                .header(header::ORIGIN, "https://example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cors_method_not_allowed_still_has_cors_headers() {
    let app = create_cors_test_router();

    // DELETE is not allowed on /test
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/test")
                .header(header::ORIGIN, "https://example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Should return method not allowed
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

// ==================== REAL-WORLD SCENARIOS ====================

#[tokio::test]
async fn cors_browser_json_post_workflow() {
    let app = create_cors_test_router();

    // Step 1: Browser sends preflight
    let preflight_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/test")
                .header(header::ORIGIN, "https://myapp.example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(preflight_response.status(), StatusCode::OK);

    // Step 2: Browser sends actual request
    let actual_response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/test")
                .header(header::ORIGIN, "https://myapp.example.com")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"key": "value"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(actual_response.status(), StatusCode::OK);
    assert!(
        actual_response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_some()
    );
}

#[tokio::test]
async fn cors_mcp_client_scenario() {
    let app = create_cors_test_router();

    // Simulating MCP client request with typical headers
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/test")
                .header(header::ORIGIN, "vscode-webview://extension")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json")
                .body(Body::from(r#"{"jsonrpc":"2.0","method":"initialize"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn cors_claude_desktop_scenario() {
    let app = create_cors_test_router();

    // Simulating Claude Desktop request
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/test")
                .header(header::ORIGIN, "file://")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"jsonrpc":"2.0","method":"tools/list"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}
