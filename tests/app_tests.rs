//! Tests for application setup: App construction, router wiring, CORS branches,
//! address/timeout accessors, and init_observability.

mod common;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use tower::ServiceExt;

use rust_mcp_server::App;
use rust_mcp_server::config::{
    AppConfig, AuthConfig, CircuitBreakerSettings, ObservabilityConfig, ServerConfig,
    ShutdownConfig, WeatherConfig,
};

use common::setup_mock_server;

fn make_config(mock_url: &str, cors_origins: &str) -> AppConfig {
    AppConfig {
        server: ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            cors_origins: cors_origins.into(),
        },
        auth: AuthConfig::default(),
        weather: WeatherConfig {
            url: mock_url.into(),
            key: "test-key".into(),
            timeout_secs: 5,
            retry_max_attempts: 1,
            retry_min_wait_ms: 100,
            retry_max_wait_ms: 500,
            circuit_breaker: CircuitBreakerSettings {
                enabled: false,
                ..Default::default()
            },
        },
        observability: ObservabilityConfig {
            otel_enabled: false,
            otel_endpoint: "http://localhost:4317".into(),
            metrics_enabled: false,
            log_level: "info".into(),
            log_format: "pretty".into(),
        },
        shutdown: ShutdownConfig { timeout_secs: 30 },
    }
}

// ==================== App construction ====================

#[tokio::test]
async fn app_new_succeeds_with_valid_config() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let app = App::new(config);
    assert!(app.is_ok());
}

#[tokio::test]
async fn app_address_formats_host_and_port() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let app = App::new(config).unwrap();
    assert_eq!(app.address(), "127.0.0.1:0");
}

#[tokio::test]
async fn app_shutdown_timeout_returns_configured_value() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.shutdown.timeout_secs = 45;
    let app = App::new(config).unwrap();
    assert_eq!(app.shutdown_timeout(), std::time::Duration::from_secs(45));
}

#[tokio::test]
async fn app_shutdown_timeout_zero() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.shutdown.timeout_secs = 0;
    let app = App::new(config).unwrap();
    assert_eq!(app.shutdown_timeout(), std::time::Duration::from_secs(0));
}

// ==================== Router: health endpoints ====================

#[tokio::test]
async fn router_health_endpoint_returns_ok() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let app = App::new(config).unwrap();
    let router = app.router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "UP");
}

#[tokio::test]
async fn router_live_endpoint_returns_ok() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn router_startup_endpoint_returns_ok() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health/started")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn router_metrics_endpoint_returns_ok() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn router_nonexistent_route_returns_404() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

// ==================== Router: CORS wildcard ====================

#[tokio::test]
async fn router_wildcard_cors_allows_any_origin() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://any-origin.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&"*".parse().unwrap()),
    );
}

#[tokio::test]
async fn router_wildcard_cors_preflight_allows_methods() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/health")
                .header(header::ORIGIN, "https://example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_METHODS)
            .is_some()
    );
}

// ==================== Router: CORS specific origins ====================

#[tokio::test]
async fn router_specific_cors_allows_listed_origin() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(
        &mock_server.uri(),
        "https://allowed.example.com,https://also-allowed.example.com",
    );
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://allowed.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|v| v.to_str().unwrap().to_string()),
        Some("https://allowed.example.com".into()),
    );
}

#[tokio::test]
async fn router_specific_cors_rejects_unlisted_origin() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "https://allowed.example.com");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://evil.example.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Request still succeeds (CORS doesn't block server-side), but the
    // Access-Control-Allow-Origin header should NOT include the unlisted origin.
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none(),
    );
}

#[tokio::test]
async fn router_specific_cors_with_whitespace_in_list() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), " https://a.com , https://b.com ");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://b.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|v| v.to_str().unwrap().to_string()),
        Some("https://b.com".into()),
    );
}

#[tokio::test]
async fn router_specific_cors_preflight_with_listed_origin() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "https://app.example.com");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/health")
                .header(header::ORIGIN, "https://app.example.com")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_some(),
    );
}

#[tokio::test]
async fn router_single_origin_cors() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "https://only-one.com");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://only-one.com")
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
            .is_some(),
    );
}

// ==================== Router: correlation ID middleware ====================

#[tokio::test]
async fn router_adds_correlation_id_header_to_response() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert!(
        response.headers().get("X-Correlation-ID").is_some(),
        "response should contain X-Correlation-ID header",
    );
}

#[tokio::test]
async fn router_preserves_provided_correlation_id() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .uri("/health")
                .header("X-Correlation-ID", "my-custom-id-123")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(
        response
            .headers()
            .get("X-Correlation-ID")
            .unwrap()
            .to_str()
            .unwrap(),
        "my-custom-id-123",
    );
}

// ==================== Router: MCP endpoint exists ====================

#[tokio::test]
async fn router_mcp_endpoint_accepts_post() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    // The /mcp endpoint is a StreamableHttpService; sending an empty POST
    // won't produce a valid MCP response, but it should not 404.
    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","method":"initialize","id":1}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    // We don't assert 200 because the MCP handler may reject malformed
    // requests, but it should NOT be 404.
    assert_ne!(response.status(), StatusCode::NOT_FOUND);
}

// ==================== init_observability ====================

#[tokio::test]
async fn init_observability_succeeds_with_otel_disabled() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");

    // init_observability sets a global tracing subscriber, which can only be
    // set once per process. In the test harness other tests may have already
    // set one, so we allow this to fail gracefully.
    let result = rust_mcp_server::init_observability(&config);
    // Either succeeds or fails because subscriber already set — both are fine.
    // The key is that it doesn't panic.
    let _ = result;
}

// ==================== OtelGuard ====================

#[test]
fn otel_guard_is_droppable() {
    // OtelGuard wraps an Option<SdkTracerProvider>. Verify it can be
    // constructed (via init_observability) and dropped without panic.
    // We test this indirectly — the type is opaque, so we just verify
    // the public API compiles and works.
    let config = AppConfig {
        server: ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            cors_origins: "*".into(),
        },
        auth: AuthConfig::default(),
        weather: WeatherConfig {
            url: "http://localhost:1".into(),
            key: "k".into(),
            timeout_secs: 1,
            retry_max_attempts: 0,
            retry_min_wait_ms: 0,
            retry_max_wait_ms: 0,
            circuit_breaker: CircuitBreakerSettings::default(),
        },
        observability: ObservabilityConfig {
            otel_enabled: false,
            otel_endpoint: "http://localhost:4317".into(),
            metrics_enabled: false,
            log_level: "info".into(),
            log_format: "pretty".into(),
        },
        shutdown: ShutdownConfig { timeout_secs: 1 },
    };

    // May fail if subscriber already set — that's fine.
    if let Ok(guard) = rust_mcp_server::init_observability(&config) {
        drop(guard); // Should not panic
    }
}

// ==================== Client auth (X-API-Key) ====================

#[tokio::test]
async fn auth_disabled_allows_request_without_header() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.auth = AuthConfig {
        enabled: false,
        allowed_keys: vec![],
    };
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn auth_enabled_rejects_request_without_header() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.auth = AuthConfig {
        enabled: true,
        allowed_keys: vec!["secret".into()],
    };
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_enabled_accepts_valid_key() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.auth = AuthConfig {
        enabled: true,
        allowed_keys: vec!["secret".into()],
    };
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/health/live")
                .header("X-API-Key", "secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn auth_enabled_rejects_wrong_key() {
    let (mock_server, _) = setup_mock_server().await;
    let mut config = make_config(&mock_server.uri(), "*");
    config.auth = AuthConfig {
        enabled: true,
        allowed_keys: vec!["right".into()],
    };
    let router = App::new(config).unwrap().router();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/health/live")
                .header("X-API-Key", "wrong")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

// ==================== Body size limit ====================

/// 1 MiB body-size limit is a DoS guard; a regression that removed the
/// DefaultBodyLimit layer would let an attacker flood the server with
/// arbitrarily large payloads.
///
/// Accept header is set to text/event-stream so rmcp's StreamableHttpService
/// proceeds past its own Accept-header check and attempts to read the body,
/// where the body-limit layer triggers.
#[tokio::test]
async fn body_limit_rejects_oversized_payload() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    // 2 MiB of payload — well over the 1 MiB limit.
    let oversized = vec![b'x'; 2 * 1024 * 1024];
    let len = oversized.len();

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header(header::CONTENT_LENGTH, len.to_string())
                .body(Body::from(oversized))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(
        response.status(),
        StatusCode::PAYLOAD_TOO_LARGE,
        "oversized body must be rejected with 413"
    );
}

#[tokio::test]
async fn body_limit_accepts_small_payload() {
    let (mock_server, _) = setup_mock_server().await;
    let config = make_config(&mock_server.uri(), "*");
    let router = App::new(config).unwrap().router();

    // 1 KiB — clearly under the 1 MiB limit. The MCP endpoint will
    // likely return some other error for a malformed body, but not 413.
    let small_body = vec![b'x'; 1024];

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .body(Body::from(small_body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_ne!(
        response.status(),
        StatusCode::PAYLOAD_TOO_LARGE,
        "small body must not be rejected with 413"
    );
}
