pub mod model;
pub mod weather_client;

pub use model::{ForecastDay, ForecastResponse, LocationResponse, WeatherResponse};
pub use weather_client::WeatherClient;

use anyhow::{Result, bail};

const MAX_INPUT_LEN: usize = 200;

/// Validated, non-empty city name (max 200 chars).
#[derive(Debug, Clone)]
pub struct CityName(String);

impl CityName {
    pub fn new(value: &str) -> Result<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("city name is required");
        }
        if trimmed.len() > MAX_INPUT_LEN {
            bail!("city name exceeds maximum length of {MAX_INPUT_LEN} characters");
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated search query (2-200 chars).
#[derive(Debug, Clone)]
pub struct SearchQuery(String);

impl SearchQuery {
    pub fn new(value: &str) -> Result<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("search query is required");
        }
        if trimmed.len() < 2 {
            bail!("search query must be at least 2 characters");
        }
        if trimmed.len() > MAX_INPUT_LEN {
            bail!("search query exceeds maximum length of {MAX_INPUT_LEN} characters");
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated forecast days (1-7).
#[derive(Debug, Clone, Copy)]
pub struct ForecastDays(u32);

impl ForecastDays {
    pub fn new(days: u32) -> Self {
        Self(days.clamp(1, 7))
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}
