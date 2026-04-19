//! Application configuration.
//!
//! Configuration is loaded by [`AppConfig::load`] from three layered sources
//! (in precedence order, last wins):
//!
//! 1. `${CONFIG_DIR}/default.toml` (default: `config/default.toml`)
//! 2. `${CONFIG_DIR}/${RUN_MODE}.toml` (default: `config/default.toml`; optional)
//! 3. Environment variables prefixed with `APP_` (e.g., `APP_SERVER_PORT=9000`
//!    maps to `server.port`)
//!
//! The `WEATHER_API_KEY` env var (without `APP_` prefix) is a special-case
//! override for `weather.key`, following the common convention of
//! unprefixed secret env vars.

use anyhow::{Context, Result};
use config::{Config as ConfigLoader, Environment, File};
use serde::Deserialize;
use std::time::Duration;

/// Top-level application configuration, assembled from TOML + env at startup.
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    /// HTTP server binding + CORS policy.
    pub server: ServerConfig,
    /// Weather API client settings: upstream URL, credentials, retry,
    /// circuit breaker.
    pub weather: WeatherConfig,
    /// Tracing, metrics, and OpenTelemetry exporter configuration.
    pub observability: ObservabilityConfig,
    /// Graceful-shutdown behavior.
    pub shutdown: ShutdownConfig,
}

/// HTTP server settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// Hostname or IP to bind the listener on. Use `0.0.0.0` to accept
    /// connections on all interfaces, `127.0.0.1` for loopback-only.
    pub host: String,
    /// TCP port to bind. `0` asks the OS for an ephemeral port (useful
    /// for tests; typically not what you want in production).
    pub port: u16,
    /// Comma-separated CORS allowlist, or `*` to allow any origin.
    /// Entries that fail to parse as `HeaderValue` are dropped with a
    /// `warn!` log at router build time.
    pub cors_origins: String,
}

impl ServerConfig {
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Weather API client configuration.
///
/// The `Debug` impl redacts `key` so tracing `?config` does not leak
/// credentials into logs.
#[derive(Clone, Deserialize)]
pub struct WeatherConfig {
    /// Upstream base URL (e.g., `https://api.weatherapi.com`). Must be
    /// non-empty; validated at [`crate::client::WeatherClient::new`].
    pub url: String,
    /// API key for the upstream service. Must be non-empty. Can be set
    /// via `WEATHER_API_KEY` env var or `weather.key` in TOML.
    pub key: String,
    /// Per-request timeout in seconds. Applies to the whole request
    /// including connect, TLS, and body download.
    pub timeout_secs: u64,
    /// Maximum retry attempts for transient failures (5xx, network
    /// errors). `0` disables retries.
    pub retry_max_attempts: u32,
    /// Minimum wait between retries (exponential backoff floor).
    pub retry_min_wait_ms: u64,
    /// Maximum wait between retries (exponential backoff ceiling).
    pub retry_max_wait_ms: u64,
    /// Circuit breaker configuration, applied in front of all weather
    /// API calls except `/health/ready` probes.
    #[serde(default)]
    pub circuit_breaker: CircuitBreakerSettings,
}

impl std::fmt::Debug for WeatherConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WeatherConfig")
            .field("url", &self.url)
            .field("key", &"[REDACTED]")
            .field("timeout_secs", &self.timeout_secs)
            .field("retry_max_attempts", &self.retry_max_attempts)
            .field("retry_min_wait_ms", &self.retry_min_wait_ms)
            .field("retry_max_wait_ms", &self.retry_max_wait_ms)
            .field("circuit_breaker", &self.circuit_breaker)
            .finish()
    }
}

impl WeatherConfig {
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs)
    }

    pub fn retry_min_wait(&self) -> Duration {
        Duration::from_millis(self.retry_min_wait_ms)
    }

    pub fn retry_max_wait(&self) -> Duration {
        Duration::from_millis(self.retry_max_wait_ms)
    }
}

/// Circuit breaker tuning.
///
/// State transitions: Closed → Open after `request_volume_threshold` requests
/// have been observed within the window with `failure_ratio` or more failing.
/// Open → HalfOpen after `delay_ms` has elapsed. HalfOpen allows
/// `half_open_requests` probe requests; any failure reopens the circuit,
/// all successes close it.
#[derive(Debug, Clone, Deserialize)]
pub struct CircuitBreakerSettings {
    /// Master enable flag. When `false`, all other fields are ignored and
    /// requests flow through unguarded.
    #[serde(default = "default_cb_enabled")]
    pub enabled: bool,
    /// Minimum requests (success + failure) in the window before the
    /// failure ratio is even evaluated. Prevents a single early failure
    /// from tripping the breaker on a cold cache.
    #[serde(default = "default_cb_request_volume_threshold")]
    pub request_volume_threshold: u64,
    /// Failure ratio threshold in `[0.0, 1.0]`. Once the volume threshold
    /// is met, the breaker trips if `failures / total >= failure_ratio`.
    #[serde(default = "default_cb_failure_ratio")]
    pub failure_ratio: f64,
    /// Minimum milliseconds the breaker stays OPEN before the next
    /// `allow_request` can transition it to HALF_OPEN. Lazy: no timer
    /// fires; the transition happens on the next call after the delay.
    #[serde(default = "default_cb_delay_ms")]
    pub delay_ms: u64,
    /// Number of probe requests allowed through in HALF_OPEN state before
    /// closing the circuit (on all-success) or reopening it (on any failure).
    #[serde(default = "default_cb_half_open_requests")]
    pub half_open_requests: u64,
}

fn default_cb_enabled() -> bool {
    true
}
fn default_cb_request_volume_threshold() -> u64 {
    10
}
fn default_cb_failure_ratio() -> f64 {
    0.5
}
fn default_cb_delay_ms() -> u64 {
    30000
}
fn default_cb_half_open_requests() -> u64 {
    3
}

impl Default for CircuitBreakerSettings {
    fn default() -> Self {
        Self {
            enabled: default_cb_enabled(),
            request_volume_threshold: default_cb_request_volume_threshold(),
            failure_ratio: default_cb_failure_ratio(),
            delay_ms: default_cb_delay_ms(),
            half_open_requests: default_cb_half_open_requests(),
        }
    }
}

impl CircuitBreakerSettings {
    pub fn delay(&self) -> Duration {
        Duration::from_millis(self.delay_ms)
    }

    pub fn to_breaker_config(&self) -> crate::common::CircuitBreakerConfig {
        crate::common::CircuitBreakerConfig {
            request_volume_threshold: self.request_volume_threshold,
            failure_ratio: self.failure_ratio,
            delay: self.delay(),
            half_open_requests: self.half_open_requests,
        }
    }
}

/// Tracing, metrics, and OpenTelemetry configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ObservabilityConfig {
    /// Enable OTLP span export to `otel_endpoint`.
    pub otel_enabled: bool,
    /// OTLP collector endpoint. For gRPC transport, typically
    /// `http://collector:4317`.
    pub otel_endpoint: String,
    /// Enable Prometheus metrics recorder + `/metrics` endpoint output.
    pub metrics_enabled: bool,
    /// tracing-subscriber EnvFilter directive (e.g. `info`,
    /// `rust_mcp_server=debug,tower_http=warn`). Overridden by `RUST_LOG`
    /// env var when set.
    pub log_level: String,
    /// Log output format: `"json"` for structured line-JSON, anything
    /// else for the compact human-readable format.
    pub log_format: String,
}

impl ObservabilityConfig {
    pub fn is_json_format(&self) -> bool {
        self.log_format.eq_ignore_ascii_case("json")
    }
}

/// Graceful-shutdown behavior.
#[derive(Debug, Clone, Deserialize)]
pub struct ShutdownConfig {
    /// Hard cap on drain duration. After a shutdown signal, axum waits
    /// for in-flight responses to complete; if they exceed this timeout,
    /// the server exits with an error-level "drain timed out" log.
    pub timeout_secs: u64,
}

impl ShutdownConfig {
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs)
    }
}

impl AppConfig {
    /// Load + merge config from TOML files and env vars.
    ///
    /// Precedence (last wins):
    /// 1. `${CONFIG_DIR:-config}/default.toml`
    /// 2. `${CONFIG_DIR:-config}/${RUN_MODE:-default}.toml` (optional)
    /// 3. `APP_`-prefixed env vars with `_` as the path separator
    ///    (e.g. `APP_SERVER_PORT=9000` → `server.port`)
    /// 4. `WEATHER_API_KEY` unprefixed env var (convention), overrides
    ///    `weather.key`.
    ///
    /// Caveat: the `config` crate uses `_` as both its prefix delimiter
    /// and its path separator, so field names containing underscores
    /// may not round-trip cleanly through env vars. Prefer TOML for
    /// fields like `timeout_secs`; use env overrides for single-segment
    /// paths.
    pub fn load() -> Result<Self> {
        let run_mode = std::env::var("RUN_MODE").unwrap_or_else(|_| "default".into());
        let config_dir = std::env::var("CONFIG_DIR").unwrap_or_else(|_| "config".into());

        let config = ConfigLoader::builder()
            .add_source(File::with_name(&format!("{}/default", config_dir)))
            .add_source(File::with_name(&format!("{}/{}", config_dir, run_mode)).required(false))
            .add_source(
                Environment::default()
                    .separator("_")
                    .prefix("APP")
                    .try_parsing(true),
            )
            .set_override_option("weather.key", std::env::var("WEATHER_API_KEY").ok())?
            .build()
            .context("failed to build configuration")?;

        config
            .try_deserialize()
            .context("failed to deserialize configuration")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_address_formats_correctly() {
        let config = ServerConfig {
            host: "127.0.0.1".into(),
            port: 8181,
            cors_origins: "*".into(),
        };
        assert_eq!(config.address(), "127.0.0.1:8181");
    }

    #[test]
    fn weather_timeout_converts_correctly() {
        let config = WeatherConfig {
            url: "http://test".into(),
            key: "key".into(),
            timeout_secs: 10,
            retry_max_attempts: 3,
            retry_min_wait_ms: 500,
            retry_max_wait_ms: 5000,
            circuit_breaker: CircuitBreakerSettings::default(),
        };
        assert_eq!(config.timeout(), Duration::from_secs(10));
    }
}
