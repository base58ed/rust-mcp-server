use anyhow::{bail, Context, Result};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use reqwest_retry::{policies::ExponentialBackoff, RetryTransientMiddleware};
use reqwest_tracing::TracingMiddleware;
use std::time::{Duration, Instant};
use tracing::instrument;

use crate::common::{CircuitBreaker, CircuitBreakerError, CircuitState};
use crate::config::WeatherConfig;

use super::model::{ForecastResponse, LocationResponse, WeatherResponse};

/// Checks HTTP response status and returns error with body context on failure.
async fn check_response(response: reqwest::Response, context: &str) -> Result<reqwest::Response> {
    if response.status().is_success() {
        return Ok(response);
    }

    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    bail!("HTTP {}: {} - {}", status, context, body)
}

/// URL-encode a query parameter value.
fn encode(s: &str) -> String {
    urlencoding::encode(s).into_owned()
}

pub struct WeatherClient {
    client: ClientWithMiddleware,
    base_url: String,
    api_key: String,
    circuit_breaker: Option<CircuitBreaker>,
}

impl WeatherClient {
    pub fn new(config: &WeatherConfig) -> Result<Self> {
        debug_assert!(!config.url.is_empty(), "weather API URL must not be empty");
        debug_assert!(!config.key.is_empty(), "weather API key must not be empty");

        let retry_policy = ExponentialBackoff::builder()
            .retry_bounds(config.retry_min_wait(), config.retry_max_wait())
            .build_with_max_retries(config.retry_max_attempts);

        let reqwest_client = reqwest::Client::builder()
            .timeout(config.timeout())
            .connect_timeout(Duration::from_secs(5))
            .build()
            .context("failed to create HTTP client")?;

        let client = ClientBuilder::new(reqwest_client)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .with(TracingMiddleware::default())
            .build();

        let circuit_breaker = if config.circuit_breaker.enabled {
            Some(CircuitBreaker::new(config.circuit_breaker.to_breaker_config()))
        } else {
            None
        };

        Ok(Self {
            client,
            base_url: config.url.clone(),
            api_key: config.key.clone(),
            circuit_breaker,
        })
    }

    /// Get the current circuit breaker state (for health checks / metrics).
    pub async fn circuit_state(&self) -> Option<CircuitState> {
        match &self.circuit_breaker {
            Some(cb) => Some(cb.state().await),
            None => None,
        }
    }

    #[instrument(skip(self), fields(city = %city))]
    pub async fn get_current_weather(&self, city: &str) -> Result<WeatherResponse> {
        debug_assert!(!city.trim().is_empty(), "city must not be empty");

        let url = format!(
            "{}/v1/current.json?q={}&key={}",
            self.base_url,
            encode(city),
            encode(&self.api_key)
        );

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .send()
                .await
                .context(format!("{} request failed", city))?;

            let response = check_response(response, city).await?;

            response
                .json()
                .await
                .context("failed to parse weather response")
        })
        .await
    }

    #[instrument(skip(self), fields(city = %city, days = %days))]
    pub async fn get_forecast(&self, city: &str, days: u32) -> Result<ForecastResponse> {
        debug_assert!(!city.trim().is_empty(), "city must not be empty");
        debug_assert!((1..=7).contains(&days), "days must be 1-7, got {}", days);

        let url = format!(
            "{}/v1/forecast.json?q={}&key={}&days={}",
            self.base_url,
            encode(city),
            encode(&self.api_key),
            days
        );

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .send()
                .await
                .context(format!("{} request failed", city))?;

            let response = check_response(response, city).await?;

            response
                .json()
                .await
                .context("failed to parse forecast response")
        })
        .await
    }

    #[instrument(skip(self), fields(query = %query))]
    pub async fn search_locations(&self, query: &str) -> Result<Vec<LocationResponse>> {
        debug_assert!(query.len() >= 2, "query must be at least 2 chars");

        let url = format!(
            "{}/v1/search.json?q={}&key={}",
            self.base_url,
            encode(query),
            encode(&self.api_key)
        );

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .send()
                .await
                .context(format!("{} request failed", query))?;

            let response = check_response(response, query).await?;

            response
                .json()
                .await
                .context("failed to parse location search response")
        })
        .await
    }

    /// Health check bypasses circuit breaker to get actual API status.
    #[instrument(skip(self))]
    pub async fn health_check(&self) -> Result<u64> {
        let url = format!(
            "{}/v1/current.json?q=London&key={}",
            self.base_url,
            encode(&self.api_key)
        );
        let start = Instant::now();

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("health check request failed")?;

        let _ = check_response(response, "health_check").await?;

        Ok(start.elapsed().as_millis() as u64)
    }

    /// Execute a request with circuit breaker protection (if enabled).
    async fn execute_with_circuit_breaker<F, Fut, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        match &self.circuit_breaker {
            Some(cb) => {
                cb.call(f).await.map_err(|e| match e {
                    CircuitBreakerError::CircuitOpen(err) => {
                        anyhow::anyhow!("service unavailable: {}", err)
                    }
                    CircuitBreakerError::ServiceError(err) => err,
                })
            }
            None => f().await,
        }
    }
}
