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

// ==================== CircuitBreakerSettings ====================

#[test]
fn circuit_breaker_settings_default_values() {
    let settings = CircuitBreakerSettings::default();
    assert!(settings.enabled);
    assert_eq!(settings.request_volume_threshold, 10);
    assert!((settings.failure_ratio - 0.5).abs() < f64::EPSILON);
    assert_eq!(settings.delay_ms, 30000);
    assert_eq!(settings.half_open_requests, 3);
}

#[test]
fn circuit_breaker_settings_delay_conversion() {
    let settings = CircuitBreakerSettings {
        delay_ms: 5000,
        ..Default::default()
    };
    assert_eq!(settings.delay(), Duration::from_millis(5000));
}

#[test]
fn circuit_breaker_settings_delay_zero() {
    let settings = CircuitBreakerSettings {
        delay_ms: 0,
        ..Default::default()
    };
    assert_eq!(settings.delay(), Duration::ZERO);
}

#[test]
fn circuit_breaker_settings_to_breaker_config() {
    let settings = CircuitBreakerSettings {
        enabled: true,
        request_volume_threshold: 20,
        failure_ratio: 0.7,
        delay_ms: 10000,
        half_open_requests: 5,
    };
    let config = settings.to_breaker_config();

    assert_eq!(config.request_volume_threshold, 20);
    assert!((config.failure_ratio - 0.7).abs() < f64::EPSILON);
    assert_eq!(config.delay, Duration::from_millis(10000));
    assert_eq!(config.half_open_requests, 5);
}

#[test]
fn circuit_breaker_settings_to_breaker_config_preserves_zero_threshold() {
    let settings = CircuitBreakerSettings {
        request_volume_threshold: 0,
        half_open_requests: 0,
        ..Default::default()
    };
    let config = settings.to_breaker_config();
    assert_eq!(config.request_volume_threshold, 0);
    assert_eq!(config.half_open_requests, 0);
}

// ==================== WeatherConfig: Large values ====================

#[test]
fn weather_config_large_timeout() {
    let config = WeatherConfig {
        url: "http://test".into(),
        key: "key".into(),
        timeout_secs: 86400, // 24 hours
        retry_max_attempts: 100,
        retry_min_wait_ms: u64::MAX / 2,
        retry_max_wait_ms: u64::MAX / 2,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert_eq!(config.timeout(), Duration::from_secs(86400));
}

#[test]
fn weather_config_retry_min_greater_than_max() {
    // Should still work - these are just durations, retry logic handles ordering
    let config = WeatherConfig {
        url: "http://test".into(),
        key: "key".into(),
        timeout_secs: 10,
        retry_max_attempts: 3,
        retry_min_wait_ms: 5000,
        retry_max_wait_ms: 100,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    assert!(config.retry_min_wait() > config.retry_max_wait());
}

// ==================== ServerConfig: Edge cases ====================

#[test]
fn server_config_empty_host() {
    let config = ServerConfig {
        host: "".into(),
        port: 8080,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), ":8080");
}

#[test]
fn server_config_max_port() {
    let config = ServerConfig {
        host: "localhost".into(),
        port: u16::MAX,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), format!("localhost:{}", u16::MAX));
}

#[test]
fn server_config_port_zero() {
    let config = ServerConfig {
        host: "localhost".into(),
        port: 0,
        cors_origins: "*".into(),
    };
    assert_eq!(config.address(), "localhost:0");
}

// ==================== ObservabilityConfig: Edge cases ====================

#[test]
fn observability_config_empty_log_format() {
    let config = ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "".into(),
        metrics_enabled: false,
        log_level: "info".into(),
        log_format: "".into(),
    };
    assert!(!config.is_json_format());
}

#[test]
fn observability_config_whitespace_log_format() {
    let config = ObservabilityConfig {
        otel_enabled: false,
        otel_endpoint: "".into(),
        metrics_enabled: false,
        log_level: "info".into(),
        log_format: "  json  ".into(),
    };
    // eq_ignore_ascii_case doesn't trim, so "  json  " != "json"
    assert!(!config.is_json_format());
}

#[test]
fn observability_config_json_exact_match() {
    for format in &["json", "JSON", "Json", "jSoN"] {
        let config = ObservabilityConfig {
            otel_enabled: false,
            otel_endpoint: "".into(),
            metrics_enabled: false,
            log_level: "info".into(),
            log_format: format.to_string(),
        };
        assert!(
            config.is_json_format(),
            "format '{}' should match JSON",
            format
        );
    }
}

#[test]
fn observability_config_non_json_formats() {
    for format in &["pretty", "text", "compact", "full", "PRETTY", ""] {
        let config = ObservabilityConfig {
            otel_enabled: false,
            otel_endpoint: "".into(),
            metrics_enabled: false,
            log_level: "info".into(),
            log_format: format.to_string(),
        };
        assert!(
            !config.is_json_format(),
            "format '{}' should not match JSON",
            format
        );
    }
}

// ==================== Debug Redaction ====================

#[test]
fn weather_config_debug_redacts_api_key() {
    let config = WeatherConfig {
        url: "http://api.example.com".into(),
        key: "super-secret-api-key-12345".into(),
        timeout_secs: 10,
        retry_max_attempts: 3,
        retry_min_wait_ms: 500,
        retry_max_wait_ms: 5000,
        circuit_breaker: CircuitBreakerSettings::default(),
    };
    let debug_output = format!("{:?}", config);
    assert!(
        !debug_output.contains("super-secret"),
        "Debug output should not contain API key"
    );
    assert!(
        debug_output.contains("[REDACTED]"),
        "Debug output should show [REDACTED]"
    );
    // Other fields should still be visible
    assert!(debug_output.contains("api.example.com"));
    assert!(debug_output.contains("10"));
}
