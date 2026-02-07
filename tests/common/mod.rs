#![allow(dead_code)]

use std::sync::Arc;
use wiremock::MockServer;

use rust_mcp_server::client::WeatherClient;
use rust_mcp_server::config::{CircuitBreakerSettings, WeatherConfig};

pub async fn setup_mock_server() -> (MockServer, Arc<WeatherClient>) {
    let mock_server = MockServer::start().await;

    let config = WeatherConfig {
        url: mock_server.uri(),
        key: "test-api-key".to_string(),
        timeout_secs: 5,
        retry_max_attempts: 1,
        retry_min_wait_ms: 100,
        retry_max_wait_ms: 500,
        circuit_breaker: CircuitBreakerSettings {
            enabled: false,
            ..Default::default()
        },
    };

    let client = Arc::new(WeatherClient::new(&config).unwrap());
    (mock_server, client)
}

pub fn sample_weather_response() -> &'static str {
    r#"{
        "location": {
            "name": "London",
            "region": "City of London",
            "country": "United Kingdom",
            "lat": 51.52,
            "lon": -0.11,
            "localtime": "2024-01-15 14:30"
        },
        "current": {
            "temp_c": 12.5,
            "temp_f": 54.5,
            "humidity": 75,
            "condition": {
                "text": "Partly cloudy",
                "icon": "//cdn.weatherapi.com/weather/64x64/day/116.png",
                "code": 1003
            },
            "wind_kph": 15.0,
            "wind_mph": 9.3,
            "wind_dir": "SW",
            "pressure_mb": 1015.0,
            "feelslike_c": 10.5,
            "feelslike_f": 50.9,
            "uv": 3.0
        }
    }"#
}

pub fn sample_forecast_response() -> &'static str {
    r#"{
        "location": {
            "name": "London",
            "region": "City of London",
            "country": "United Kingdom",
            "lat": 51.52,
            "lon": -0.11,
            "localtime": "2024-01-15 14:30"
        },
        "forecast": {
            "forecastday": [
                {
                    "date": "2024-01-15",
                    "day": {
                        "maxtemp_c": 14.0,
                        "maxtemp_f": 57.2,
                        "mintemp_c": 8.0,
                        "mintemp_f": 46.4,
                        "avgtemp_c": 11.0,
                        "avgtemp_f": 51.8,
                        "maxwind_kph": 20.0,
                        "maxwind_mph": 12.4,
                        "totalprecip_mm": 2.5,
                        "avghumidity": 70,
                        "daily_chance_of_rain": 60,
                        "condition": {
                            "text": "Light rain",
                            "icon": "//cdn.weatherapi.com/weather/64x64/day/296.png",
                            "code": 1183
                        },
                        "uv": 2.0
                    }
                }
            ]
        }
    }"#
}

pub fn sample_location_response() -> &'static str {
    r#"[
        {
            "id": 2801268,
            "name": "London",
            "region": "City of London",
            "country": "United Kingdom",
            "lat": 51.52,
            "lon": -0.11
        },
        {
            "id": 2801275,
            "name": "London",
            "region": "Ontario",
            "country": "Canada",
            "lat": 42.98,
            "lon": -81.25
        }
    ]"#
}
