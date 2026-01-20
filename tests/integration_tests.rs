use rust_mcp_server::client::model::{ForecastResult, WeatherResult};
use rust_mcp_server::common::generate_trace_id;
use rust_mcp_server::prompt::PromptProvider;
use rust_mcp_server::resource::ResourceProvider;
use std::collections::HashMap;

#[test]
fn trace_id_generation_is_unique() {
    let ids: Vec<_> = (0..1000).map(|_| generate_trace_id()).collect();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(ids.len(), unique.len(), "trace IDs should be unique");
}

#[test]
fn trace_id_has_correct_format() {
    let id = generate_trace_id();
    assert_eq!(id.len(), 16, "trace ID should be 16 hex characters");
    assert!(
        id.chars().all(|c| c.is_ascii_hexdigit()),
        "trace ID should contain only hex characters"
    );
}

#[test]
fn resource_provider_lists_all_resources() {
    let provider = ResourceProvider::new(8080);
    let resources = provider.list_resources();

    assert_eq!(resources.len(), 3);

    let uris: Vec<_> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert!(uris.contains(&"config://server-info"));
    assert!(uris.contains(&"docs://tools"));
    assert!(uris.contains(&"config://api-endpoints"));
}

#[test]
fn resource_provider_reads_server_info() {
    let provider = ResourceProvider::new(8080);
    let content = provider.read_resource("config://server-info");

    assert!(content.is_some());
}

#[test]
fn resource_provider_returns_none_for_unknown_uri() {
    let provider = ResourceProvider::new(8080);
    let content = provider.read_resource("unknown://resource");

    assert!(content.is_none());
}

#[test]
fn prompt_provider_lists_all_prompts() {
    let provider = PromptProvider::new();
    let prompts = provider.list_prompts();

    assert_eq!(prompts.len(), 4);

    let names: Vec<_> = prompts.iter().map(|p| p.name.as_str()).collect();
    assert!(names.contains(&"code_review"));
    assert!(names.contains(&"explain_code"));
    assert!(names.contains(&"debug_help"));
    assert!(names.contains(&"write_tests"));
}

#[test]
fn prompt_provider_returns_code_review_prompt() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert("code".to_string(), "fn main() {}".to_string());

    let result = provider.get_prompt("code_review", &args);
    assert!(result.is_some());

    let prompt = result.unwrap();
    assert!(!prompt.messages.is_empty());
}

#[test]
fn prompt_provider_returns_none_for_unknown_prompt() {
    let provider = PromptProvider::new();
    let args = HashMap::new();

    let result = provider.get_prompt("unknown_prompt", &args);
    assert!(result.is_none());
}

#[test]
fn weather_result_celsius_conversion() {
    use rust_mcp_server::client::model::{Condition, CurrentWeather, Location, WeatherResponse};

    let response = WeatherResponse {
        location: Location {
            name: "Tokyo".to_string(),
            region: "Tokyo".to_string(),
            country: "Japan".to_string(),
            lat: 35.69,
            lon: 139.69,
            localtime: "2024-01-15 10:00".to_string(),
        },
        current: CurrentWeather {
            temp_c: 10.0,
            temp_f: 50.0,
            humidity: 60,
            condition: Condition {
                text: "Clear".to_string(),
                icon: "icon.png".to_string(),
                code: 1000,
            },
            wind_kph: 15.0,
            wind_mph: 9.3,
            wind_dir: "N".to_string(),
            pressure_mb: 1013.0,
            feelslike_c: 8.0,
            feelslike_f: 46.4,
            uv: 5.0,
        },
    };

    let result = WeatherResult::from_response(response.clone(), "celsius");
    assert_eq!(result.temperature, 10.0);
    assert_eq!(result.unit, "°C");
    assert_eq!(result.wind_unit, "km/h");

    let result_f = WeatherResult::from_response(response, "fahrenheit");
    assert_eq!(result_f.temperature, 50.0);
    assert_eq!(result_f.unit, "°F");
    assert_eq!(result_f.wind_unit, "mph");
}

#[test]
fn forecast_result_conversion() {
    use rust_mcp_server::client::model::{
        Condition, DayForecast, Forecast, ForecastDay, ForecastResponse, Location,
    };

    let response = ForecastResponse {
        location: Location {
            name: "Paris".to_string(),
            region: "Ile-de-France".to_string(),
            country: "France".to_string(),
            lat: 48.87,
            lon: 2.33,
            localtime: "2024-01-15 12:00".to_string(),
        },
        forecast: Forecast {
            forecastday: vec![ForecastDay {
                date: "2024-01-15".to_string(),
                day: DayForecast {
                    maxtemp_c: 12.0,
                    maxtemp_f: 53.6,
                    mintemp_c: 5.0,
                    mintemp_f: 41.0,
                    avgtemp_c: 8.5,
                    avgtemp_f: 47.3,
                    maxwind_kph: 25.0,
                    maxwind_mph: 15.5,
                    totalprecip_mm: 3.0,
                    avghumidity: 80,
                    daily_chance_of_rain: 70,
                    condition: Condition {
                        text: "Rain".to_string(),
                        icon: "rain.png".to_string(),
                        code: 1183,
                    },
                    uv: 2.0,
                },
            }],
        },
    };

    let result = ForecastResult::from_response(response, "celsius");
    assert_eq!(result.city, "Paris");
    assert_eq!(result.forecasts.len(), 1);
    assert_eq!(result.forecasts[0].high, 12.0);
    assert_eq!(result.forecasts[0].low, 5.0);
    assert_eq!(result.forecasts[0].unit, "°C");
}
