use anyhow::{Context, Result, bail};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use reqwest_retry::{RetryTransientMiddleware, policies::ExponentialBackoff};
use std::borrow::Cow;
use std::time::{Duration, Instant};
use tracing::instrument;

use crate::common::{CircuitBreaker, CircuitBreakerError, CircuitState};
use crate::config::WeatherConfig;
use crate::observability::api_key;

use super::model::{ForecastResponse, LocationResponse, WeatherResponse};
use super::{CityName, ForecastDays, SearchQuery};

/// Max bytes of upstream error body included in error messages.
const MAX_ERROR_BODY_LEN: usize = 256;

/// Checks HTTP response status and returns error with body context on failure.
async fn check_response(response: reqwest::Response, context: &str) -> Result<reqwest::Response> {
    if response.status().is_success() {
        return Ok(response);
    }

    let status = response.status();
    let mut body = response.text().await.unwrap_or_default();
    body.truncate(MAX_ERROR_BODY_LEN);
    bail!("HTTP {}: {} - {}", status, context, body)
}

pub struct WeatherClient {
    client: ClientWithMiddleware,
    base_url: String,
    api_key: String,
    circuit_breaker: Option<CircuitBreaker>,
}

impl WeatherClient {
    pub fn new(config: &WeatherConfig) -> Result<Self> {
        if config.url.trim().is_empty() {
            bail!("weather API URL is required (set `weather.url` in config or APP_WEATHER_URL env var)");
        }
        if config.key.trim().is_empty() {
            bail!("weather API key is required (set WEATHER_API_KEY env var or `weather.key` in config)");
        }

        let retry_policy = ExponentialBackoff::builder()
            .retry_bounds(config.retry_min_wait(), config.retry_max_wait())
            .build_with_max_retries(config.retry_max_attempts);

        let reqwest_client = reqwest::Client::builder()
            .timeout(config.timeout())
            .connect_timeout(Duration::from_secs(5))
            .build()
            .context("failed to create HTTP client")?;

        let client = ClientBuilder::new(reqwest_client)
            .with(
                RetryTransientMiddleware::new_with_policy(retry_policy)
                    .with_retry_log_level(tracing::Level::DEBUG),
            )
            .build();

        let circuit_breaker = if config.circuit_breaker.enabled {
            Some(CircuitBreaker::new(
                config.circuit_breaker.to_breaker_config(),
            ))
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

    /// Resolve the effective API key: per-request override (from `X-API-Key` header)
    /// takes precedence, falling back to the configured key.
    fn effective_api_key(&self) -> Cow<'_, str> {
        if let Some(key) = api_key::try_get_override() {
            Cow::Owned(key)
        } else {
            Cow::Borrowed(&self.api_key)
        }
    }

    #[instrument(skip(self), fields(city = %city.as_str()))]
    pub async fn get_current_weather(&self, city: &CityName) -> Result<WeatherResponse> {
        let url = format!("{}/v1/current.json", self.base_url);
        let api_key = self.effective_api_key();

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .query(&[("q", city.as_str()), ("key", api_key.as_ref())])
                .send()
                .await
                .context(format!("{} request failed", city.as_str()))?;

            let response = check_response(response, city.as_str()).await?;

            response
                .json()
                .await
                .context("failed to parse weather response")
        })
        .await
    }

    #[instrument(skip(self), fields(city = %city.as_str(), days = %days.value()))]
    pub async fn get_forecast(
        &self,
        city: &CityName,
        days: ForecastDays,
    ) -> Result<ForecastResponse> {
        let url = format!("{}/v1/forecast.json", self.base_url);
        let days_str = days.value().to_string();
        let api_key = self.effective_api_key();

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .query(&[
                    ("q", city.as_str()),
                    ("key", api_key.as_ref()),
                    ("days", &days_str),
                ])
                .send()
                .await
                .context(format!("{} request failed", city.as_str()))?;

            let response = check_response(response, city.as_str()).await?;

            response
                .json()
                .await
                .context("failed to parse forecast response")
        })
        .await
    }

    #[instrument(skip(self), fields(query = %query.as_str()))]
    pub async fn search_locations(&self, query: &SearchQuery) -> Result<Vec<LocationResponse>> {
        let url = format!("{}/v1/search.json", self.base_url);
        let api_key = self.effective_api_key();

        self.execute_with_circuit_breaker(|| async {
            let response = self
                .client
                .get(&url)
                .query(&[("q", query.as_str()), ("key", api_key.as_ref())])
                .send()
                .await
                .context(format!("{} request failed", query.as_str()))?;

            let response = check_response(response, query.as_str()).await?;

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
        let url = format!("{}/v1/current.json", self.base_url);
        let start = Instant::now();

        let response = self
            .client
            .get(&url)
            .query(&[("q", "London"), ("key", self.api_key.as_str())])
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
            Some(cb) => cb.call(f).await.map_err(|e| match e {
                CircuitBreakerError::CircuitOpen(err) => {
                    anyhow::anyhow!("service unavailable: {}", err)
                }
                CircuitBreakerError::ServiceError(err) => err,
            }),
            None => f().await,
        }
    }
}
