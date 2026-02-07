mod common;

use rust_mcp_server::client::{CityName, ForecastDays, SearchQuery};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path, query_param},
};

use common::{
    sample_forecast_response, sample_location_response, sample_weather_response, setup_mock_server,
};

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
    let result = client.get_forecast(&city, ForecastDays::new(3)).await;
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
