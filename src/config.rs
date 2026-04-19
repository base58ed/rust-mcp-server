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

use anyhow::{Context, Result, bail, ensure};
use config::{Config as ConfigLoader, Environment, File};
use serde::Deserialize;
use std::time::Duration;

/// Top-level application configuration, assembled from TOML + env at startup.
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    /// HTTP server binding + CORS policy.
    pub server: ServerConfig,
    /// Optional client authentication via the `X-API-Key` header.
    #[serde(default)]
    pub auth: AuthConfig,
    /// Weather API client settings: upstream URL, credentials, retry,
    /// circuit breaker.
    pub weather: WeatherConfig,
    /// Tracing, metrics, and OpenTelemetry exporter configuration.
    pub observability: ObservabilityConfig,
    /// Graceful-shutdown behavior.
    pub shutdown: ShutdownConfig,
}

/// Optional client authentication.
///
/// When `enabled = true`, every incoming HTTP request must carry an
/// `X-API-Key` header whose value appears in `allowed_keys`; otherwise
/// the server returns `401 Unauthorized`.
///
/// When `enabled = false` (default), the auth middleware is a no-op.
/// Appropriate for local development or trusted-network deployments;
/// flip to `true` when the server is reachable from untrusted clients.
///
/// This is **client-facing** authentication. It is separate from the
/// API key used for outbound calls to the weather API — that key lives
/// in `weather.key` regardless of this setting.
///
/// The `Debug` impl redacts `allowed_keys` so the keys never leak into
/// logs via a `?config` span.
#[derive(Clone, Default, Deserialize)]
pub struct AuthConfig {
    /// Master switch. Default: `false`.
    #[serde(default)]
    pub enabled: bool,
    /// Keys that are accepted when `enabled = true`. Compared against
    /// the inbound `X-API-Key` header using constant-time byte equality.
    /// Must be non-empty when `enabled = true`.
    #[serde(default)]
    pub allowed_keys: Vec<String>,
}

impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("enabled", &self.enabled)
            .field("allowed_keys", &format!("[{} REDACTED]", self.allowed_keys.len()))
            .finish()
    }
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

        let parsed: Self = config
            .try_deserialize()
            .context("failed to deserialize configuration")?;

        parsed.validate().context("invalid configuration")?;

        // Startup banner — tracing subscriber may not be initialized yet
        // (init_observability runs after load), so use eprintln for visibility.
        eprintln!(
            "config loaded: profile={run_mode} dir={config_dir} \
             server={}:{} otel={} metrics={} breaker={} log_format={}",
            parsed.server.host,
            parsed.server.port,
            parsed.observability.otel_enabled,
            parsed.observability.metrics_enabled,
            parsed.weather.circuit_breaker.enabled,
            parsed.observability.log_format,
        );

        Ok(parsed)
    }

    /// Verify the loaded config is internally consistent.
    ///
    /// Catches misconfigurations that deserialize successfully but would cause
    /// obscure runtime failures: zero-valued timeouts, out-of-range ratios,
    /// min>max retry bounds, unknown log formats, empty required fields.
    /// Called at the end of [`AppConfig::load`]; also useful directly in
    /// tests that construct an `AppConfig` by hand.
    pub fn validate(&self) -> Result<()> {
        // ServerConfig
        ensure!(
            !self.server.host.trim().is_empty(),
            "server.host must not be empty"
        );

        // AuthConfig
        if self.auth.enabled {
            ensure!(
                !self.auth.allowed_keys.is_empty(),
                "auth.enabled=true requires at least one entry in auth.allowed_keys"
            );
            for key in &self.auth.allowed_keys {
                ensure!(
                    !key.trim().is_empty(),
                    "auth.allowed_keys must not contain empty strings"
                );
            }
        }

        // WeatherConfig
        ensure!(
            !self.weather.url.trim().is_empty(),
            "weather.url must not be empty"
        );
        ensure!(
            !self.weather.key.trim().is_empty(),
            "weather.key must not be empty (set WEATHER_API_KEY env var)"
        );
        ensure!(
            self.weather.timeout_secs > 0,
            "weather.timeout_secs must be > 0 (got 0 would cause instant timeouts)"
        );
        ensure!(
            self.weather.retry_min_wait_ms <= self.weather.retry_max_wait_ms,
            "weather.retry_min_wait_ms ({}) must be <= retry_max_wait_ms ({})",
            self.weather.retry_min_wait_ms,
            self.weather.retry_max_wait_ms
        );

        // CircuitBreakerSettings (only when enabled)
        let cb = &self.weather.circuit_breaker;
        if cb.enabled {
            ensure!(
                (0.0..=1.0).contains(&cb.failure_ratio),
                "circuit_breaker.failure_ratio must be in [0.0, 1.0] (got {})",
                cb.failure_ratio
            );
            ensure!(
                cb.request_volume_threshold > 0,
                "circuit_breaker.request_volume_threshold must be > 0"
            );
            ensure!(
                cb.half_open_requests > 0,
                "circuit_breaker.half_open_requests must be > 0"
            );
        }

        // ObservabilityConfig
        match self.observability.log_format.to_ascii_lowercase().as_str() {
            "json" | "pretty" | "compact" => {}
            other => bail!(
                "observability.log_format must be one of: json, pretty, compact (got {:?})",
                other
            ),
        }
        ensure!(
            !self.observability.log_level.trim().is_empty(),
            "observability.log_level must not be empty"
        );
        if self.observability.otel_enabled {
            ensure!(
                !self.observability.otel_endpoint.trim().is_empty(),
                "observability.otel_endpoint must not be empty when otel_enabled=true"
            );
        }

        // ShutdownConfig
        ensure!(
            self.shutdown.timeout_secs > 0,
            "shutdown.timeout_secs must be > 0"
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_config() -> AppConfig {
        AppConfig {
            server: ServerConfig {
                host: "127.0.0.1".into(),
                port: 8181,
                cors_origins: "*".into(),
            },
            auth: AuthConfig::default(),
            weather: WeatherConfig {
                url: "http://api.example.com".into(),
                key: "k".into(),
                timeout_secs: 10,
                retry_max_attempts: 3,
                retry_min_wait_ms: 500,
                retry_max_wait_ms: 5000,
                circuit_breaker: CircuitBreakerSettings::default(),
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

    #[test]
    fn validate_accepts_good_config() {
        valid_config().validate().expect("valid config should pass");
    }

    #[test]
    fn validate_rejects_empty_url() {
        let mut c = valid_config();
        c.weather.url = "".into();
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("weather.url"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_empty_key() {
        let mut c = valid_config();
        c.weather.key = "".into();
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("weather.key"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_zero_timeout() {
        let mut c = valid_config();
        c.weather.timeout_secs = 0;
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("timeout_secs"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_inverted_retry_bounds() {
        let mut c = valid_config();
        c.weather.retry_min_wait_ms = 5000;
        c.weather.retry_max_wait_ms = 500;
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("retry_min_wait_ms"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_out_of_range_failure_ratio() {
        let mut c = valid_config();
        c.weather.circuit_breaker.failure_ratio = 2.0;
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("failure_ratio"), "unexpected: {err}");
    }

    #[test]
    fn validate_allows_out_of_range_failure_ratio_when_disabled() {
        let mut c = valid_config();
        c.weather.circuit_breaker.enabled = false;
        c.weather.circuit_breaker.failure_ratio = 99.0;
        c.validate()
            .expect("disabled breaker shouldn't validate its fields");
    }

    #[test]
    fn validate_rejects_zero_request_volume_threshold() {
        let mut c = valid_config();
        c.weather.circuit_breaker.request_volume_threshold = 0;
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("request_volume_threshold"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_unknown_log_format() {
        let mut c = valid_config();
        c.observability.log_format = "xml".into();
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("log_format"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_empty_otel_endpoint_when_enabled() {
        let mut c = valid_config();
        c.observability.otel_enabled = true;
        c.observability.otel_endpoint = "".into();
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("otel_endpoint"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_zero_shutdown_timeout() {
        let mut c = valid_config();
        c.shutdown.timeout_secs = 0;
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("shutdown.timeout_secs"), "unexpected: {err}");
    }

    #[test]
    fn validate_rejects_enabled_auth_with_empty_keys() {
        let mut c = valid_config();
        c.auth.enabled = true;
        c.auth.allowed_keys = vec![];
        let err = c.validate().unwrap_err().to_string();
        assert!(
            err.contains("auth.allowed_keys") || err.contains("allowed_keys"),
            "unexpected: {err}"
        );
    }

    #[test]
    fn validate_rejects_enabled_auth_with_empty_string_key() {
        let mut c = valid_config();
        c.auth.enabled = true;
        c.auth.allowed_keys = vec!["valid".into(), "".into()];
        let err = c.validate().unwrap_err().to_string();
        assert!(err.contains("allowed_keys"), "unexpected: {err}");
    }

    #[test]
    fn validate_allows_disabled_auth_with_empty_keys() {
        let mut c = valid_config();
        c.auth.enabled = false;
        c.auth.allowed_keys = vec![];
        c.validate().expect("disabled auth should allow empty keys");
    }

    #[test]
    fn auth_config_debug_redacts_keys() {
        let c = AuthConfig {
            enabled: true,
            allowed_keys: vec!["supersecret-abc".into(), "anothersecret-xyz".into()],
        };
        let debug = format!("{c:?}");
        assert!(
            !debug.contains("supersecret"),
            "Debug output leaked key: {debug}"
        );
        assert!(
            !debug.contains("anothersecret"),
            "Debug output leaked key: {debug}"
        );
        assert!(debug.contains("2"), "count should be present: {debug}");
    }
}
