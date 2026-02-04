//! Tests for health check handlers

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;
use wiremock::{Mock, ResponseTemplate, matchers::method};

use common::{sample_weather_response, setup_mock_server};
use rust_mcp_server::health::{
    checks::HealthState, health_handler, live_handler, ready_handler, startup_handler,
};

fn create_test_router(state: HealthState) -> Router {
    use axum::routing::get;
    Router::new()
        .route("/health", get(health_handler))
        .route("/health/live", get(live_handler))
        .route("/health/ready", get(ready_handler))
        .route("/health/started", get(startup_handler))
        .with_state(state)
}

#[tokio::test]
async fn health_endpoint_returns_up() {
    let (_mock_server, client) = setup_mock_server().await;
    let state = HealthState {
        weather_client: client,
    };
    let app = create_test_router(state);

    let response = app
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
    assert_eq!(json["checks"]["server"], "up");
}

#[tokio::test]
async fn live_endpoint_returns_ok() {
    let (_mock_server, client) = setup_mock_server().await;
    let state = HealthState {
        weather_client: client,
    };
    let app = create_test_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(body.as_ref(), b"OK");
}

#[tokio::test]
async fn startup_endpoint_returns_ok() {
    let (_mock_server, client) = setup_mock_server().await;
    let state = HealthState {
        weather_client: client,
    };
    let app = create_test_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/started")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(body.as_ref(), b"OK");
}

#[tokio::test]
async fn ready_endpoint_returns_up_when_api_healthy() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let state = HealthState {
        weather_client: client,
    };
    let app = create_test_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/ready")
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
    assert_eq!(json["checks"]["weather_api"]["status"], "up");
    assert!(
        json["checks"]["weather_api"]["latency_ms"]
            .as_u64()
            .is_some()
    );
}

#[tokio::test]
async fn ready_endpoint_returns_down_when_api_unhealthy() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Server Error"))
        .mount(&mock_server)
        .await;

    let state = HealthState {
        weather_client: client,
    };
    let app = create_test_router(state);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["status"], "DOWN");
    assert_eq!(json["checks"]["weather_api"]["status"], "down");
    assert!(json["checks"]["weather_api"]["error"].as_str().is_some());
}
