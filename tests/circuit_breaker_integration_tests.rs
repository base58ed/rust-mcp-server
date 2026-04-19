//! End-to-end circuit breaker tests through the full WeatherClient stack.
//!
//! Every other integration test in the suite runs with
//! `circuit_breaker.enabled = false` — so there has been no coverage for the
//! breaker-enabled path: trip, short-circuit, and half-open recovery.

use std::sync::Arc;
use std::time::Duration;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use rust_mcp_server::client::{CityName, WeatherClient};
use rust_mcp_server::config::{CircuitBreakerSettings, WeatherConfig};

fn config(url: &str) -> WeatherConfig {
    WeatherConfig {
        url: url.into(),
        key: "test-key".into(),
        timeout_secs: 5,
        // No retries so a single upstream 500 maps to one breaker failure.
        retry_max_attempts: 0,
        retry_min_wait_ms: 10,
        retry_max_wait_ms: 50,
        circuit_breaker: CircuitBreakerSettings {
            enabled: true,
            request_volume_threshold: 3,
            failure_ratio: 0.5,
            delay_ms: 200,
            half_open_requests: 1,
        },
    }
}

#[tokio::test]
async fn breaker_trips_and_short_circuits_subsequent_calls() {
    let mock_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&mock_server)
        .await;

    let client = Arc::new(WeatherClient::new(&config(&mock_server.uri())).unwrap());
    let city = CityName::new("London").unwrap();

    // Drive enough failures through to trip the breaker. With volume=3 and
    // ratio=0.5, three failures in a row meet both conditions.
    for _ in 0..3 {
        assert!(client.get_current_weather(&city).await.is_err());
    }

    // Subsequent call must be short-circuited — the error should mention
    // "service unavailable" (from CircuitBreakerError::CircuitOpen mapping)
    // and the upstream should NOT receive another request.
    let before = mock_server.received_requests().await.unwrap().len();
    let err = client
        .get_current_weather(&city)
        .await
        .expect_err("circuit should be open");
    let after = mock_server.received_requests().await.unwrap().len();

    assert!(
        err.to_string().contains("service unavailable"),
        "expected short-circuit error, got: {err}"
    );
    assert_eq!(
        before, after,
        "circuit was open but upstream got another request"
    );
}

#[tokio::test]
async fn breaker_transitions_to_half_open_after_delay() {
    let mock_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&mock_server)
        .await;

    let client = Arc::new(WeatherClient::new(&config(&mock_server.uri())).unwrap());
    let city = CityName::new("London").unwrap();

    // Trip the breaker.
    for _ in 0..3 {
        assert!(client.get_current_weather(&city).await.is_err());
    }
    let trip_count = mock_server.received_requests().await.unwrap().len();

    // While open, calls are short-circuited.
    let _ = client.get_current_weather(&city).await;
    assert_eq!(
        mock_server.received_requests().await.unwrap().len(),
        trip_count,
        "calls while open must not reach upstream"
    );

    // After the delay, the next call should attempt a probe (HalfOpen).
    tokio::time::sleep(Duration::from_millis(250)).await;
    let _ = client.get_current_weather(&city).await;
    assert_eq!(
        mock_server.received_requests().await.unwrap().len(),
        trip_count + 1,
        "breaker should allow a probe after delay elapsed"
    );
}

#[tokio::test]
async fn breaker_closes_after_successful_probe() {
    let mock_server = MockServer::start().await;

    // First scope: all 500s (to trip the breaker)
    let fail_mock = Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(3)
        .mount_as_scoped(&mock_server)
        .await;

    let client = Arc::new(WeatherClient::new(&config(&mock_server.uri())).unwrap());
    let city = CityName::new("London").unwrap();

    for _ in 0..3 {
        assert!(client.get_current_weather(&city).await.is_err());
    }
    drop(fail_mock);

    // Now install success mock for the probe + subsequent calls.
    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"{"location":{"name":"London","region":"","country":"","lat":0.0,"lon":0.0,"localtime":"2024-01-01 00:00"},"current":{"temp_c":10.0,"temp_f":50.0,"humidity":80,"condition":{"text":"Clear","icon":"","code":1000},"wind_kph":5.0,"wind_mph":3.1,"wind_dir":"N","pressure_mb":1013.0,"feelslike_c":10.0,"feelslike_f":50.0,"uv":0.0}}"#,
            ),
        )
        .mount(&mock_server)
        .await;

    // Wait past the delay → HalfOpen probe succeeds → breaker closes.
    tokio::time::sleep(Duration::from_millis(250)).await;

    // Probe call: first one after delay should succeed.
    assert!(client.get_current_weather(&city).await.is_ok());

    // Subsequent calls should also succeed (breaker is closed now).
    assert!(client.get_current_weather(&city).await.is_ok());
}
