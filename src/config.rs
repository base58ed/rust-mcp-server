use anyhow::{Context, Result};
use config::{Config as ConfigLoader, Environment, File};
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub weather: WeatherConfig,
    pub observability: ObservabilityConfig,
    pub shutdown: ShutdownConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

impl ServerConfig {
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct WeatherConfig {
    pub url: String,
    pub key: String,
    pub timeout_secs: u64,
    pub retry_max_attempts: u32,
    pub retry_min_wait_ms: u64,
    pub retry_max_wait_ms: u64,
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

#[derive(Debug, Clone, Deserialize)]
pub struct ObservabilityConfig {
    pub otel_enabled: bool,
    pub otel_endpoint: String,
    pub metrics_enabled: bool,
    pub log_level: String,
    pub log_format: String,
}

impl ObservabilityConfig {
    pub fn is_json_format(&self) -> bool {
        self.log_format.eq_ignore_ascii_case("json")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShutdownConfig {
    pub timeout_secs: u64,
}

impl ShutdownConfig {
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs)
    }
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let run_mode = std::env::var("RUN_MODE").unwrap_or_else(|_| "development".into());
        let config_dir = std::env::var("CONFIG_DIR").unwrap_or_else(|_| "config".into());

        let config = ConfigLoader::builder()
            // Start with default config
            .add_source(File::with_name(&format!("{}/default", config_dir)))
            // Layer on environment-specific config
            .add_source(File::with_name(&format!("{}/{}", config_dir, run_mode)).required(false))
            // Layer on environment variables (e.g., WEATHER_KEY -> weather.key)
            .add_source(
                Environment::default()
                    .separator("_")
                    .prefix("APP")
                    .try_parsing(true),
            )
            // Special handling for WEATHER_API_KEY
            .set_override_option(
                "weather.key",
                std::env::var("WEATHER_API_KEY").ok(),
            )?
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
            port: 8080,
        };
        assert_eq!(config.address(), "127.0.0.1:8080");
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
        };
        assert_eq!(config.timeout(), Duration::from_secs(10));
    }
}
