//! Tests for configuration structs

use rust_mcp_server::config::{
    CircuitBreakerSettings, ObservabilityConfig, ServerConfig, ShutdownConfig, WeatherConfig,
};
use std::time::Duration;

#[test]
fn server_config_address_with_localhost() {
    let config = ServerConfig {
        host: "localhost".into(),
        port: 3000,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), "localhost:3000");
}

#[test]
fn server_config_address_with_ipv4() {
    let config = ServerConfig {
        host: "192.168.1.100".into(),
        port: 8181,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), "192.168.1.100:8181");
}

#[test]
fn server_config_address_with_ipv6() {
    let config = ServerConfig {
        host: "::1".into(),
        port: 9000,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), "::1:9000");
}

#[test]
fn server_config_address_with_wildcard() {
    let config = ServerConfig {
        host: "0.0.0.0".into(),
        port: 80,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), "0.0.0.0:80");
}

#[test]
fn weather_config_timeout_conversion() {
    let config = WeatherConfig {
        url: "http://api.example.com".into(),
        key: "secret".into(),
        timeout_secs: 30,
        retry_max_attempts: 3,
        retry_min_wait_ms: 100,
        retry_max_wait_ms: 1000,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert_eq!(config.timeout(), Duration::from_secs(30));
}

#[test]
fn weather_config_retry_min_wait_conversion() {
    let config = WeatherConfig {
        url: "http://api.example.com".into(),
        key: "secret".into(),
        timeout_secs: 10,
        retry_max_attempts: 3,
        retry_min_wait_ms: 500,
        retry_max_wait_ms: 5000,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert_eq!(config.retry_min_wait(), Duration::from_millis(500));
}

#[test]
fn weather_config_retry_max_wait_conversion() {
    let config = WeatherConfig {
        url: "http://api.example.com".into(),
        key: "secret".into(),
        timeout_secs: 10,
        retry_max_attempts: 3,
        retry_min_wait_ms: 500,
        retry_max_wait_ms: 5000,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert_eq!(config.retry_max_wait(), Duration::from_millis(5000));
}

#[test]
fn weather_config_zero_timeout() {
    let config = WeatherConfig {
        url: "http://api.example.com".into(),
        key: "secret".into(),
        timeout_secs: 0,
        retry_max_attempts: 0,
        retry_min_wait_ms: 0,
        retry_max_wait_ms: 0,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert_eq!(config.timeout(), Duration::ZERO);
    assert_eq!(config.retry_min_wait(), Duration::ZERO);
    assert_eq!(config.retry_max_wait(), Duration::ZERO);
}

#[test]
fn observability_config_is_json_format_true() {
    let config = ObservabilityConfig {
        otel_enabled: true,
        otel_endpoint: "http://localhost:4317".into(),
        metrics_enabled: true,
        log_level: "info".into(),
        log_format: "json".into(),
    };
    assert!(config.is_json_format());
}

#[test]
fn observability_config_is_json_format_case_insensitive() {
    let config = ObservabilityConfig {
        otel_enabled: true,
        otel_endpoint: "http://localhost:4317".into(),
        metrics_enabled: true,
        log_level: "info".into(),
        log_format: "JSON".into(),
    };
    assert!(config.is_json_format());

    let config2 = ObservabilityConfig {
        otel_enabled: true,
        otel_endpoint: "http://localhost:4317".into(),
        metrics_enabled: true,
        log_level: "info".into(),
        log_format: "Json".into(),
    };
    assert!(config2.is_json_format());
}

#[test]
fn observability_config_is_json_format_false_for_pretty() {
    let config = ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "".into(),
        metrics_enabled: false,
        log_level: "debug".into(),
        log_format: "pretty".into(),
    };
    assert!(!config.is_json_format());
}

#[test]
fn observability_config_is_json_format_false_for_text() {
    let config = ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "".into(),
        metrics_enabled: false,
        log_level: "debug".into(),
        log_format: "text".into(),
    };
    assert!(!config.is_json_format());
}

#[test]
fn shutdown_config_timeout_conversion() {
    let config = ShutdownConfig { timeout_secs: 30 };
    assert_eq!(config.timeout(), Duration::from_secs(30));
}

#[test]
fn shutdown_config_zero_timeout() {
    let config = ShutdownConfig { timeout_secs: 0 };
    assert_eq!(config.timeout(), Duration::ZERO);
}

#[test]
fn shutdown_config_large_timeout() {
    let config = ShutdownConfig { timeout_secs: 3600 };
    assert_eq!(config.timeout(), Duration::from_secs(3600));
}
