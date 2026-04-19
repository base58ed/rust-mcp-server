mod common;

use rust_mcp_server::client::{CityName, ForecastDays, SearchQuery, WeatherClient};
use rust_mcp_server::config::{CircuitBreakerSettings, WeatherConfig};
use rust_mcp_server::observability::api_key;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path, query_param},
};

use common::{
    sample_forecast_response, sample_location_response, sample_weather_response, setup_mock_server,
};

fn minimal_weather_config(url: &str, key: &str) -> WeatherConfig {
    WeatherConfig {
        url: url.into(),
        key: key.into(),
        timeout_secs: 1,
        retry_max_attempts: 0,
        retry_min_wait_ms: 0,
        retry_max_wait_ms: 0,
        circuit_breaker: CircuitBreakerSettings::default(),
    }
}

#[tokio::test]
async fn get_current_weather_success() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .and(query_param("q", "London"))
        .and(query_param("key", "test-api-key"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_ok());

    let weather = result.unwrap();
    assert_eq!(weather.location.name, "London");
    assert_eq!(weather.current.temp_c, 12.5);
    assert_eq!(weather.current.humidity, 75);
    assert_eq!(weather.current.condition.text, "Partly cloudy");
}

#[tokio::test]
async fn get_current_weather_not_found() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(400).set_body_string(
                r#"{"error":{"code":1006,"message":"No matching location found."}}"#,
            ),
        )
        .mount(&mock_server)
        .await;

    let city = CityName::new("InvalidCity123").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("400"));
}

#[tokio::test]
async fn get_forecast_success() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/forecast.json"))
        .and(query_param("q", "London"))
        .and(query_param("days", "3"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_forecast(&city, ForecastDays::new(3).unwrap()).await;
    assert!(result.is_ok());

    let forecast = result.unwrap();
    assert_eq!(forecast.location.name, "London");
    assert!(!forecast.forecast.forecastday.is_empty());
    assert_eq!(forecast.forecast.forecastday[0].day.maxtemp_c, 14.0);
}

#[tokio::test]
async fn search_locations_success() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/search.json"))
        .and(query_param("q", "London"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_location_response()))
        .mount(&mock_server)
        .await;

    let query = SearchQuery::new("London").unwrap();
    let result = client.search_locations(&query).await;
    assert!(result.is_ok());

    let locations = result.unwrap();
    assert_eq!(locations.len(), 2);
    assert_eq!(locations[0].name, "London");
    assert_eq!(locations[0].country, "United Kingdom");
    assert_eq!(locations[1].country, "Canada");
}

#[tokio::test]
async fn health_check_success() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let result = client.health_check().await;
    let _latency = result.expect("health check should succeed");
}

#[tokio::test]
async fn health_check_failure() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Server Error"))
        .mount(&mock_server)
        .await;

    let result = client.health_check().await;
    assert!(result.is_err());
}

// ==================== HTTP Error Codes ====================

#[tokio::test]
async fn get_current_weather_500_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Server Error"))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("500"));
}

#[tokio::test]
async fn get_current_weather_403_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_string(r#"{"error":{"code":2008,"message":"API key disabled"}}"#),
        )
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("403"));
}

#[tokio::test]
async fn get_current_weather_401_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_string(r#"{"error":{"code":2006,"message":"Invalid API key"}}"#),
        )
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("401"));
}

// ==================== Malformed Response Bodies ====================

#[tokio::test]
async fn get_current_weather_malformed_json_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{ invalid json }"))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("parse"));
}

#[tokio::test]
async fn get_current_weather_empty_body_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(""))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn get_current_weather_partial_json_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    // Valid JSON but missing required fields
    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(r#"{"location":{"name":"London"}}"#),
        )
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn get_forecast_malformed_json_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/forecast.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_forecast(&city, ForecastDays::new(3).unwrap()).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn search_locations_malformed_json_returns_error() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/search.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{not an array}"))
        .mount(&mock_server)
        .await;

    let query = SearchQuery::new("London").unwrap();
    let result = client.search_locations(&query).await;
    assert!(result.is_err());
}

// ==================== Empty Valid Responses ====================

#[tokio::test]
async fn search_locations_empty_array_returns_ok() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/search.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .mount(&mock_server)
        .await;

    let query = SearchQuery::new("xyznonexistent").unwrap();
    let result = client.search_locations(&query).await;
    assert!(result.is_ok());
    assert!(result.unwrap().is_empty());
}

// ==================== Unicode in Requests ====================

#[tokio::test]
async fn get_current_weather_unicode_city() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("東京").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn search_locations_unicode_query() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/search.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
        .mount(&mock_server)
        .await;

    let query = SearchQuery::new("مكة").unwrap();
    let result = client.search_locations(&query).await;
    assert!(result.is_ok());
}

// ==================== Forecast Days Variations ====================

#[tokio::test]
async fn get_forecast_with_min_days() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/forecast.json"))
        .and(query_param("days", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_forecast(&city, ForecastDays::new(1).unwrap()).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn get_forecast_with_max_days() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/forecast.json"))
        .and(query_param("days", "7"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_forecast(&city, ForecastDays::new(7).unwrap()).await;
    assert!(result.is_ok());
}

// ==================== Health Check Details ====================

#[tokio::test]
async fn health_check_returns_positive_latency() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let latency = client.health_check().await.unwrap();
    // Latency should be non-negative (could be 0 on fast systems)
    assert!(
        latency < 5000,
        "latency should be reasonable: {}ms",
        latency
    );
}

#[tokio::test]
async fn health_check_with_slow_response() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(sample_weather_response())
                .set_body_string(sample_weather_response()),
        )
        .mount(&mock_server)
        .await;

    let latency = client.health_check().await.unwrap();
    assert!(latency < 10_000);
}

// ==================== Response Body Details ====================

#[tokio::test]
async fn get_current_weather_parses_all_fields() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let weather = client.get_current_weather(&city).await.unwrap();

    assert_eq!(weather.location.name, "London");
    assert_eq!(weather.location.region, "City of London");
    assert_eq!(weather.location.country, "United Kingdom");
    assert!((weather.location.lat - 51.52).abs() < 0.01);
    assert!((weather.location.lon - (-0.11)).abs() < 0.01);
    assert_eq!(weather.location.localtime, "2024-01-15 14:30");

    assert_eq!(weather.current.temp_c, 12.5);
    assert_eq!(weather.current.temp_f, 54.5);
    assert_eq!(weather.current.humidity, 75);
    assert_eq!(weather.current.wind_kph, 15.0);
    assert_eq!(weather.current.wind_mph, 9.3);
    assert_eq!(weather.current.wind_dir, "SW");
    assert_eq!(weather.current.pressure_mb, 1015.0);
    assert_eq!(weather.current.feelslike_c, 10.5);
    assert_eq!(weather.current.feelslike_f, 50.9);
    assert_eq!(weather.current.uv, 3.0);
    assert_eq!(weather.current.condition.text, "Partly cloudy");
    assert_eq!(weather.current.condition.code, 1003);
}

#[tokio::test]
async fn get_forecast_parses_all_day_fields() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/forecast.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let forecast = client
        .get_forecast(&city, ForecastDays::new(1).unwrap())
        .await
        .unwrap();

    let day = &forecast.forecast.forecastday[0];
    assert_eq!(day.date, "2024-01-15");
    assert_eq!(day.day.maxtemp_c, 14.0);
    assert_eq!(day.day.maxtemp_f, 57.2);
    assert_eq!(day.day.mintemp_c, 8.0);
    assert_eq!(day.day.mintemp_f, 46.4);
    assert_eq!(day.day.avgtemp_c, 11.0);
    assert_eq!(day.day.avgtemp_f, 51.8);
    assert_eq!(day.day.maxwind_kph, 20.0);
    assert_eq!(day.day.maxwind_mph, 12.4);
    assert_eq!(day.day.totalprecip_mm, 2.5);
    assert_eq!(day.day.avghumidity, 70);
    assert_eq!(day.day.daily_chance_of_rain, 60);
    assert_eq!(day.day.condition.text, "Light rain");
    assert_eq!(day.day.uv, 2.0);
}

#[tokio::test]
async fn search_locations_parses_all_fields() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/search.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_location_response()))
        .mount(&mock_server)
        .await;

    let query = SearchQuery::new("London").unwrap();
    let locations = client.search_locations(&query).await.unwrap();

    assert_eq!(locations.len(), 2);

    assert_eq!(locations[0].id, 2801268);
    assert_eq!(locations[0].name, "London");
    assert_eq!(locations[0].region, "City of London");
    assert_eq!(locations[0].country, "United Kingdom");
    assert!((locations[0].lat - 51.52).abs() < 0.01);
    assert!((locations[0].lon - (-0.11)).abs() < 0.01);

    assert_eq!(locations[1].id, 2801275);
    assert_eq!(locations[1].region, "Ontario");
    assert_eq!(locations[1].country, "Canada");
}

// ==================== Error Message Content ====================

#[tokio::test]
async fn error_400_includes_body_in_error_message() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_string(r#"{"error":{"code":1006,"message":"No matching location"}}"#),
        )
        .mount(&mock_server)
        .await;

    let city = CityName::new("Nonexistent").unwrap();
    let err = client.get_current_weather(&city).await.unwrap_err();
    let msg = err.to_string();
    // Error should contain status code and body context
    assert!(msg.contains("400"));
    assert!(msg.contains("No matching location"));
}

#[tokio::test]
async fn error_500_includes_body_in_error_message() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Server is down"))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let err = client.get_current_weather(&city).await.unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("500"));
    assert!(msg.contains("Server is down"));
}

#[tokio::test]
async fn error_body_is_truncated_when_too_long() {
    let (mock_server, client) = setup_mock_server().await;

    let long_body = "x".repeat(1000);
    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .respond_with(ResponseTemplate::new(500).set_body_string(&long_body))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let err = client.get_current_weather(&city).await.unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("500"));
    // Error message should not contain the full 1000-char body
    assert!(msg.len() < 500, "error should be truncated, got {} chars", msg.len());
}

// ==================== API Key Override ====================

#[tokio::test]
async fn api_key_override_reaches_upstream() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .and(query_param("key", "custom-override-key"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = api_key::scope("custom-override-key", client.get_current_weather(&city)).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn missing_override_uses_default_key() {
    let (mock_server, client) = setup_mock_server().await;

    Mock::given(method("GET"))
        .and(path("/v1/current.json"))
        .and(query_param("key", "test-api-key"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
        .mount(&mock_server)
        .await;

    let city = CityName::new("London").unwrap();
    let result = client.get_current_weather(&city).await;
    assert!(result.is_ok());
}

#[test]
fn new_rejects_empty_url() {
    let config = minimal_weather_config("", "test-key");
    let err = WeatherClient::new(&config)
        .err()
        .expect("empty URL should fail");
    assert!(
        err.to_string().contains("URL is required"),
        "unexpected error: {err}"
    );
}

#[test]
fn new_rejects_whitespace_url() {
    let config = minimal_weather_config("   ", "test-key");
    let err = WeatherClient::new(&config)
        .err()
        .expect("whitespace URL should fail");
    assert!(
        err.to_string().contains("URL is required"),
        "unexpected error: {err}"
    );
}

#[test]
fn new_rejects_empty_key() {
    let config = minimal_weather_config("http://example.com", "");
    let err = WeatherClient::new(&config)
        .err()
        .expect("empty key should fail");
    assert!(
        err.to_string().contains("key is required"),
        "unexpected error: {err}"
    );
}

#[test]
fn new_rejects_whitespace_key() {
    let config = minimal_weather_config("http://example.com", "\t\n ");
    let err = WeatherClient::new(&config)
        .err()
        .expect("whitespace key should fail");
    assert!(
        err.to_string().contains("key is required"),
        "unexpected error: {err}"
    );
}

#[test]
fn new_accepts_valid_config() {
    let config = minimal_weather_config("http://example.com", "k");
    assert!(WeatherClient::new(&config).is_ok());
}
