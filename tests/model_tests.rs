//! Tests for model conversion logic: WeatherResult, ForecastResult, LocationResult
//!
//! Covers: unit conversions, edge values, empty forecasts, Unicode in fields,
//! negative temperatures, extreme values, and serialization.

use rust_mcp_server::client::TemperatureUnit;
use rust_mcp_server::client::model::{
    Condition, CurrentWeather, DayForecast, Forecast, ForecastDay, ForecastResponse,
    ForecastResult, Location, LocationResponse, LocationResult, WeatherResponse, WeatherResult,
};

fn make_location(name: &str, country: &str) -> Location {
    Location {
        name: name.to_string(),
        region: "Region".to_string(),
        country: country.to_string(),
        lat: 0.0,
        lon: 0.0,
        localtime: "2024-01-15 12:00".to_string(),
    }
}

fn make_current_weather(temp_c: f64, temp_f: f64) -> CurrentWeather {
    CurrentWeather {
        temp_c,
        temp_f,
        humidity: 50,
        condition: Condition {
            text: "Clear".to_string(),
            icon: "clear.png".to_string(),
            code: 1000,
        },
        wind_kph: 10.0,
        wind_mph: 6.2,
        wind_dir: "N".to_string(),
        pressure_mb: 1013.0,
        feelslike_c: temp_c - 2.0,
        feelslike_f: temp_f - 3.6,
        uv: 5.0,
    }
}

fn make_weather_response(temp_c: f64, temp_f: f64) -> WeatherResponse {
    WeatherResponse {
        location: make_location("TestCity", "TestCountry"),
        current: make_current_weather(temp_c, temp_f),
    }
}

fn make_forecast_day(date: &str, max_c: f64, min_c: f64, max_f: f64, min_f: f64) -> ForecastDay {
    ForecastDay {
        date: date.to_string(),
        day: DayForecast {
            maxtemp_c: max_c,
            maxtemp_f: max_f,
            mintemp_c: min_c,
            mintemp_f: min_f,
            avgtemp_c: (max_c + min_c) / 2.0,
            avgtemp_f: (max_f + min_f) / 2.0,
            maxwind_kph: 15.0,
            maxwind_mph: 9.3,
            totalprecip_mm: 0.0,
            avghumidity: 60,
            daily_chance_of_rain: 10,
            condition: Condition {
                text: "Sunny".to_string(),
                icon: "sun.png".to_string(),
                code: 1000,
            },
            uv: 4.0,
        },
    }
}

// ==================== WeatherResult: Celsius ====================

#[test]
fn weather_result_celsius_uses_correct_fields() {
    let response = make_weather_response(25.0, 77.0);
    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);

    assert_eq!(result.temperature, 25.0);
    assert_eq!(result.unit, "°C");
    assert_eq!(result.wind_speed, 10.0);
    assert_eq!(result.wind_unit, "km/h");
    assert_eq!(result.feels_like, 23.0); // 25.0 - 2.0
}

// ==================== WeatherResult: Fahrenheit ====================

#[test]
fn weather_result_fahrenheit_uses_correct_fields() {
    let response = make_weather_response(25.0, 77.0);
    let result = WeatherResult::from_response(response, TemperatureUnit::Fahrenheit);

    assert_eq!(result.temperature, 77.0);
    assert_eq!(result.unit, "°F");
    assert_eq!(result.wind_speed, 6.2);
    assert_eq!(result.wind_unit, "mph");
    assert_eq!(result.feels_like, 73.4); // 77.0 - 3.6
}

// ==================== WeatherResult: Default unit ====================

#[test]
fn weather_result_default_unit_is_celsius() {
    let response = make_weather_response(25.0, 77.0);
    let result = WeatherResult::from_response(response, TemperatureUnit::default());

    assert_eq!(result.temperature, 25.0);
    assert_eq!(result.unit, "°C");
}

// ==================== WeatherResult: Extreme values ====================

#[test]
fn weather_result_negative_temperatures() {
    let response = make_weather_response(-40.0, -40.0);
    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);

    assert_eq!(result.temperature, -40.0);
    assert_eq!(result.feels_like, -42.0);
}

#[test]
fn weather_result_zero_temperature() {
    let response = make_weather_response(0.0, 32.0);
    let result_c = WeatherResult::from_response(response.clone(), TemperatureUnit::Celsius);
    let result_f = WeatherResult::from_response(response, TemperatureUnit::Fahrenheit);

    assert_eq!(result_c.temperature, 0.0);
    assert_eq!(result_f.temperature, 32.0);
}

#[test]
fn weather_result_very_high_temperature() {
    let response = make_weather_response(56.7, 134.0); // Death Valley record
    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);

    assert_eq!(result.temperature, 56.7);
}

// ==================== WeatherResult: Location and metadata ====================

#[test]
fn weather_result_preserves_city_and_country() {
    let mut response = make_weather_response(20.0, 68.0);
    response.location.name = "São Paulo".to_string();
    response.location.country = "Brazil".to_string();

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.city, "São Paulo");
    assert_eq!(result.country, "Brazil");
}

#[test]
fn weather_result_preserves_condition_text() {
    let mut response = make_weather_response(20.0, 68.0);
    response.current.condition.text = "Heavy rain shower".to_string();

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.condition, "Heavy rain shower");
}

#[test]
fn weather_result_preserves_wind_direction() {
    let mut response = make_weather_response(20.0, 68.0);
    response.current.wind_dir = "SSW".to_string();

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.wind_direction, "SSW");
}

#[test]
fn weather_result_preserves_uv_index() {
    let mut response = make_weather_response(20.0, 68.0);
    response.current.uv = 11.0; // Extreme UV

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.uv_index, 11.0);
}

#[test]
fn weather_result_preserves_local_time() {
    let mut response = make_weather_response(20.0, 68.0);
    response.location.localtime = "2025-12-25 23:59".to_string();

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.local_time, "2025-12-25 23:59");
}

#[test]
fn weather_result_preserves_humidity() {
    let mut response = make_weather_response(20.0, 68.0);
    response.current.humidity = 100;

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.humidity, 100);
}

// ==================== WeatherResult: Serialization ====================

#[test]
fn weather_result_serializes_to_valid_json() {
    let response = make_weather_response(25.0, 77.0);
    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    let json = serde_json::to_string(&result).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["city"], "TestCity");
    assert_eq!(parsed["temperature"], 25.0);
    assert_eq!(parsed["unit"], "°C");
}

#[test]
fn weather_result_with_unicode_serializes_correctly() {
    let mut response = make_weather_response(25.0, 77.0);
    response.location.name = "東京".to_string();
    response.location.country = "日本".to_string();
    response.current.condition.text = "晴れ".to_string();

    let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);
    let json = serde_json::to_string(&result).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["city"], "東京");
    assert_eq!(parsed["country"], "日本");
    assert_eq!(parsed["condition"], "晴れ");
}

// ==================== ForecastResult: Celsius ====================

#[test]
fn forecast_result_celsius_uses_correct_fields() {
    let response = ForecastResponse {
        location: make_location("London", "UK"),
        forecast: Forecast {
            forecastday: vec![make_forecast_day("2024-01-15", 15.0, 5.0, 59.0, 41.0)],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.city, "London");
    assert_eq!(result.country, "UK");
    assert_eq!(result.forecasts.len(), 1);
    assert_eq!(result.forecasts[0].high, 15.0);
    assert_eq!(result.forecasts[0].low, 5.0);
    assert_eq!(result.forecasts[0].unit, "°C");
}

#[test]
fn forecast_result_fahrenheit_uses_correct_fields() {
    let response = ForecastResponse {
        location: make_location("London", "UK"),
        forecast: Forecast {
            forecastday: vec![make_forecast_day("2024-01-15", 15.0, 5.0, 59.0, 41.0)],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Fahrenheit);
    assert_eq!(result.forecasts[0].high, 59.0);
    assert_eq!(result.forecasts[0].low, 41.0);
    assert_eq!(result.forecasts[0].unit, "°F");
}

// ==================== ForecastResult: Multiple days ====================

#[test]
fn forecast_result_with_multiple_days() {
    let response = ForecastResponse {
        location: make_location("London", "UK"),
        forecast: Forecast {
            forecastday: vec![
                make_forecast_day("2024-01-15", 15.0, 5.0, 59.0, 41.0),
                make_forecast_day("2024-01-16", 12.0, 3.0, 53.6, 37.4),
                make_forecast_day("2024-01-17", 18.0, 8.0, 64.4, 46.4),
            ],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.forecasts.len(), 3);
    assert_eq!(result.forecasts[0].date, "2024-01-15");
    assert_eq!(result.forecasts[1].date, "2024-01-16");
    assert_eq!(result.forecasts[2].date, "2024-01-17");
    assert_eq!(result.forecasts[2].high, 18.0);
}

// ==================== ForecastResult: Empty forecast ====================

#[test]
fn forecast_result_with_empty_forecastday() {
    let response = ForecastResponse {
        location: make_location("London", "UK"),
        forecast: Forecast {
            forecastday: vec![],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.city, "London");
    assert!(result.forecasts.is_empty());
}

// ==================== ForecastResult: Extreme temperatures ====================

#[test]
fn forecast_result_with_negative_temperatures() {
    let response = ForecastResponse {
        location: make_location("Yakutsk", "Russia"),
        forecast: Forecast {
            forecastday: vec![make_forecast_day("2024-01-15", -30.0, -50.0, -22.0, -58.0)],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.forecasts[0].high, -30.0);
    assert_eq!(result.forecasts[0].low, -50.0);
}

#[test]
fn forecast_result_preserves_metadata() {
    let mut day = make_forecast_day("2024-01-15", 20.0, 10.0, 68.0, 50.0);
    day.day.avghumidity = 95;
    day.day.daily_chance_of_rain = 100;
    day.day.uv = 0.0;
    day.day.condition.text = "Torrential rain".to_string();

    let response = ForecastResponse {
        location: make_location("Mumbai", "India"),
        forecast: Forecast {
            forecastday: vec![day],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.forecasts[0].humidity, 95);
    assert_eq!(result.forecasts[0].chance_of_rain, 100);
    assert_eq!(result.forecasts[0].uv_index, 0.0);
    assert_eq!(result.forecasts[0].condition, "Torrential rain");
}

// ==================== ForecastResult: Serialization ====================

#[test]
fn forecast_result_serializes_to_valid_json() {
    let response = ForecastResponse {
        location: make_location("Paris", "France"),
        forecast: Forecast {
            forecastday: vec![make_forecast_day("2024-01-15", 10.0, 2.0, 50.0, 35.6)],
        },
    };

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    let json = serde_json::to_string(&result).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["city"], "Paris");
    assert_eq!(parsed["forecasts"][0]["date"], "2024-01-15");
    assert_eq!(parsed["forecasts"][0]["high"], 10.0);
}

// ==================== LocationResult ====================

#[test]
fn location_result_from_response() {
    let response = LocationResponse {
        id: 12345,
        name: "London".to_string(),
        region: "City of London".to_string(),
        country: "United Kingdom".to_string(),
        lat: 51.52,
        lon: -0.11,
    };

    let result = LocationResult::from(response);
    assert_eq!(result.name, "London");
    assert_eq!(result.region, "City of London");
    assert_eq!(result.country, "United Kingdom");
    assert!((result.latitude - 51.52).abs() < 0.001);
    assert!((result.longitude - (-0.11)).abs() < 0.001);
}

#[test]
fn location_result_with_unicode_name() {
    let response = LocationResponse {
        id: 1,
        name: "القاهرة".to_string(),
        region: "القاهرة الكبرى".to_string(),
        country: "مصر".to_string(),
        lat: 30.04,
        lon: 31.24,
    };

    let result = LocationResult::from(response);
    assert_eq!(result.name, "القاهرة");
    assert_eq!(result.country, "مصر");
}

#[test]
fn location_result_with_negative_coordinates() {
    let response = LocationResponse {
        id: 2,
        name: "Buenos Aires".to_string(),
        region: "Buenos Aires".to_string(),
        country: "Argentina".to_string(),
        lat: -34.61,
        lon: -58.38,
    };

    let result = LocationResult::from(response);
    assert!(result.latitude < 0.0);
    assert!(result.longitude < 0.0);
}

#[test]
fn location_result_with_zero_coordinates() {
    let response = LocationResponse {
        id: 3,
        name: "Null Island".to_string(),
        region: "Gulf of Guinea".to_string(),
        country: "International Waters".to_string(),
        lat: 0.0,
        lon: 0.0,
    };

    let result = LocationResult::from(response);
    assert_eq!(result.latitude, 0.0);
    assert_eq!(result.longitude, 0.0);
}

#[test]
fn location_result_serializes_to_valid_json() {
    let response = LocationResponse {
        id: 1,
        name: "Tokyo".to_string(),
        region: "Tokyo".to_string(),
        country: "Japan".to_string(),
        lat: 35.69,
        lon: 139.69,
    };

    let result = LocationResult::from(response);
    let json = serde_json::to_string(&result).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["name"], "Tokyo");
    assert_eq!(parsed["country"], "Japan");
    // id is NOT in LocationResult (it's dropped in conversion)
    assert!(parsed.get("id").is_none());
}

// ==================== TemperatureUnit ====================

#[test]
fn temperature_unit_default_is_celsius() {
    assert_eq!(TemperatureUnit::default(), TemperatureUnit::Celsius);
}

#[test]
fn temperature_unit_is_celsius() {
    assert!(TemperatureUnit::Celsius.is_celsius());
    assert!(!TemperatureUnit::Fahrenheit.is_celsius());
}

#[test]
fn temperature_unit_symbols() {
    assert_eq!(TemperatureUnit::Celsius.temp_symbol(), "°C");
    assert_eq!(TemperatureUnit::Fahrenheit.temp_symbol(), "°F");
    assert_eq!(TemperatureUnit::Celsius.wind_unit(), "km/h");
    assert_eq!(TemperatureUnit::Fahrenheit.wind_unit(), "mph");
}

#[test]
fn temperature_unit_serde_round_trip() {
    let json = serde_json::to_string(&TemperatureUnit::Celsius).unwrap();
    assert_eq!(json, r#""celsius""#);

    let json = serde_json::to_string(&TemperatureUnit::Fahrenheit).unwrap();
    assert_eq!(json, r#""fahrenheit""#);
}

#[test]
fn temperature_unit_deserialize_case_insensitive() {
    for input in &["\"celsius\"", "\"CELSIUS\"", "\"Celsius\"", "\"cElSiUs\""] {
        let unit: TemperatureUnit = serde_json::from_str(input).unwrap();
        assert_eq!(unit, TemperatureUnit::Celsius, "input: {input}");
    }

    for input in &[
        "\"fahrenheit\"",
        "\"FAHRENHEIT\"",
        "\"Fahrenheit\"",
        "\"fAhReNhEiT\"",
    ] {
        let unit: TemperatureUnit = serde_json::from_str(input).unwrap();
        assert_eq!(unit, TemperatureUnit::Fahrenheit, "input: {input}");
    }
}

#[test]
fn temperature_unit_unknown_string_returns_error() {
    // Values outside the {celsius, fahrenheit} set must fail deserialization
    // rather than silently falling back to Celsius — typos like "kelvin" or
    // "F" should surface as validation errors at the tool boundary.
    for input in &["\"kelvin\"", "\"\"", "\"unknown\"", "\"K\"", "\"F\"", "\"C\""] {
        let result: std::result::Result<TemperatureUnit, _> = serde_json::from_str(input);
        assert!(result.is_err(), "input {input} should fail to deserialize");
    }
}
