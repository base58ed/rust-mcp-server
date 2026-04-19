pub mod model;
pub mod weather_client;

pub use model::{ForecastDay, ForecastResponse, LocationResponse, WeatherResponse};
pub use weather_client::WeatherClient;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

/// Temperature unit for weather data.
///
/// Default (via `Default::default()`) is Celsius. Deserialization accepts
/// `"celsius"` or `"fahrenheit"` case-insensitively; any other value is a
/// deserialization error (surfaced as `VALIDATION` at the tool boundary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, schemars::JsonSchema)]
pub enum TemperatureUnit {
    #[default]
    #[serde(rename = "celsius")]
    Celsius,
    #[serde(rename = "fahrenheit")]
    Fahrenheit,
}

impl TemperatureUnit {
    pub fn is_celsius(self) -> bool {
        self == Self::Celsius
    }

    pub fn temp_symbol(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }

    pub fn wind_unit(self) -> &'static str {
        match self {
            Self::Celsius => "km/h",
            Self::Fahrenheit => "mph",
        }
    }
}

impl<'de> Deserialize<'de> for TemperatureUnit {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        if s.eq_ignore_ascii_case("celsius") {
            Ok(Self::Celsius)
        } else if s.eq_ignore_ascii_case("fahrenheit") {
            Ok(Self::Fahrenheit)
        } else {
            Err(serde::de::Error::unknown_variant(
                &s,
                &["celsius", "fahrenheit"],
            ))
        }
    }
}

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

/// Validated forecast days (1-7 inclusive).
///
/// Constructed via `ForecastDays::new`, which returns an error for out-of-range
/// input. This is a behavior change from the prior silent-clamp implementation;
/// it makes misuse visible at the tool boundary instead of masking it.
#[derive(Debug, Clone, Copy)]
pub struct ForecastDays(u32);

impl ForecastDays {
    pub fn new(days: u32) -> Result<Self> {
        if !(1..=7).contains(&days) {
            bail!("forecast days must be between 1 and 7 (got {days})");
        }
        Ok(Self(days))
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}
