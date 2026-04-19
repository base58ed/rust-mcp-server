//! Tests for AppConfig::load() — verifies layered config merging and
//! env-var overrides against real temp-dir TOML files.
//!
//! Runs serially via a mutex because AppConfig::load() reads process-global
//! env vars (RUN_MODE, CONFIG_DIR, WEATHER_API_KEY) that concurrent tests
//! would stomp on each other.

use std::sync::Mutex;
use tempfile::TempDir;

use rust_mcp_server::config::AppConfig;

// Serialize all tests in this file so env-var manipulation doesn't race.
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn write_config(dir: &std::path::Path, name: &str, contents: &str) {
    let path = dir.join(format!("{name}.toml"));
    std::fs::write(path, contents).unwrap();
}

fn valid_default() -> &'static str {
    r#"
[server]
host = "127.0.0.1"
port = 8181
cors_origins = "*"

[weather]
url = "http://default.example.com"
key = "default-key"
timeout_secs = 10
retry_max_attempts = 3
retry_min_wait_ms = 500
retry_max_wait_ms = 5000

[weather.circuit_breaker]
enabled = true
request_volume_threshold = 10
failure_ratio = 0.5
delay_ms = 30000
half_open_requests = 3

[observability]
otel_enabled = false
otel_endpoint = "http://localhost:4317"
metrics_enabled = true
log_level = "info"
log_format = "pretty"

[shutdown]
timeout_secs = 30
"#
}

struct EnvGuard {
    to_restore: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    fn new(keys: &[&'static str]) -> Self {
        let to_restore = keys
            .iter()
            .map(|k| (*k, std::env::var(*k).ok()))
            .collect();
        for k in keys {
            unsafe { std::env::remove_var(k) };
        }
        Self { to_restore }
    }

    fn set(&self, key: &str, value: &str) {
        unsafe { std::env::set_var(key, value) };
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in &self.to_restore {
            match v {
                Some(val) => unsafe { std::env::set_var(k, val) },
                None => unsafe { std::env::remove_var(k) },
            }
        }
    }
}

#[test]
fn load_reads_default_toml() {
    let _guard = ENV_LOCK.lock().unwrap();
    let env = EnvGuard::new(&["RUN_MODE", "CONFIG_DIR", "WEATHER_API_KEY"]);

    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "default", valid_default());
    env.set("CONFIG_DIR", dir.path().to_str().unwrap());

    let config = AppConfig::load().expect("load should succeed");
    assert_eq!(config.server.port, 8181);
    assert_eq!(config.weather.url, "http://default.example.com");
    assert_eq!(config.weather.key, "default-key");
}

#[test]
fn load_layers_profile_over_default() {
    let _guard = ENV_LOCK.lock().unwrap();
    let env = EnvGuard::new(&["RUN_MODE", "CONFIG_DIR", "WEATHER_API_KEY"]);

    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "default", valid_default());
    write_config(
        dir.path(),
        "production",
        r#"
[server]
port = 9000

[weather]
url = "http://prod.example.com"
"#,
    );

    env.set("CONFIG_DIR", dir.path().to_str().unwrap());
    env.set("RUN_MODE", "production");

    let config = AppConfig::load().expect("load should succeed");
    assert_eq!(config.server.port, 9000, "profile should override port");
    assert_eq!(
        config.weather.url, "http://prod.example.com",
        "profile should override url"
    );
    // Fields not in production.toml should fall through to default.
    assert_eq!(
        config.weather.key, "default-key",
        "non-overridden field should use default"
    );
}

#[test]
fn load_weather_api_key_env_var_overrides_toml() {
    let _guard = ENV_LOCK.lock().unwrap();
    let env = EnvGuard::new(&["RUN_MODE", "CONFIG_DIR", "WEATHER_API_KEY"]);

    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "default", valid_default());
    env.set("CONFIG_DIR", dir.path().to_str().unwrap());
    env.set("WEATHER_API_KEY", "from-env");

    let config = AppConfig::load().expect("load should succeed");
    assert_eq!(config.weather.key, "from-env");
}

#[test]
fn load_missing_profile_toml_is_not_fatal() {
    let _guard = ENV_LOCK.lock().unwrap();
    let env = EnvGuard::new(&["RUN_MODE", "CONFIG_DIR", "WEATHER_API_KEY"]);

    let dir = TempDir::new().unwrap();
    write_config(dir.path(), "default", valid_default());
    env.set("CONFIG_DIR", dir.path().to_str().unwrap());
    env.set("RUN_MODE", "nonexistent_profile");

    // default.toml still loads; missing profile file is optional.
    let config = AppConfig::load().expect("missing profile file must be tolerated");
    assert_eq!(config.server.port, 8181);
}

#[test]
fn load_fails_validation_on_bad_default_toml() {
    let _guard = ENV_LOCK.lock().unwrap();
    let env = EnvGuard::new(&["RUN_MODE", "CONFIG_DIR", "WEATHER_API_KEY"]);

    let dir = TempDir::new().unwrap();
    // Missing required key is caught by validate().
    let bad = valid_default().replace("key = \"default-key\"", "key = \"\"");
    write_config(dir.path(), "default", &bad);
    env.set("CONFIG_DIR", dir.path().to_str().unwrap());

    let err = AppConfig::load()
        .err()
        .expect("empty key should fail validation");
    assert!(
        err.to_string().contains("invalid configuration")
            || err
                .chain()
                .any(|e| e.to_string().contains("weather.key")),
        "unexpected error chain: {err:#}"
    );
}
