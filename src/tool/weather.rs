use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{
        Annotated, CallToolResult, GetPromptRequestParam, GetPromptResult,
        ListPromptsResult, ListResourcesResult, PaginatedRequestParam,
        ReadResourceRequestParam, ReadResourceResult, ServerCapabilities, ServerInfo,
    },
    service::RequestContext,
    schemars, tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::client::WeatherClient;
use crate::client::model::{ForecastResult, LocationResult, WeatherResult};
use crate::observability::McpMetrics;
use crate::prompt::PromptProvider;
use crate::resource::ResourceProvider;

use super::result::ToolCallResult;

const MAX_INPUT_LEN: usize = 200;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct GetWeatherRequest {
    #[schemars(description = "City name (e.g., 'London', 'New York', 'Tokyo')")]
    pub city: String,
    #[schemars(description = "Temperature unit: 'celsius' or 'fahrenheit'")]
    #[serde(default = "default_unit")]
    pub unit: String,
}

fn default_unit() -> String {
    "celsius".to_string()
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct GetForecastRequest {
    #[schemars(description = "City name")]
    pub city: String,
    #[schemars(description = "Number of days to forecast (1-7)")]
    #[serde(default = "default_days")]
    pub days: u32,
    #[schemars(description = "Temperature unit: 'celsius' or 'fahrenheit'")]
    #[serde(default = "default_unit")]
    pub unit: String,
}

fn default_days() -> u32 {
    3
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct SearchLocationsRequest {
    #[schemars(description = "Search query (partial city name, postal code, or coordinates)")]
    pub query: String,
}

#[derive(Clone)]
pub struct WeatherTools {
    client: Arc<WeatherClient>,
    metrics: McpMetrics,
    tool_router: ToolRouter<Self>,
    resource_provider: ResourceProvider,
    prompt_provider: PromptProvider,
}

impl WeatherTools {
    pub fn new(client: Arc<WeatherClient>, server_port: u16) -> Self {
        Self {
            client,
            metrics: McpMetrics::new(),
            tool_router: Self::tool_router(),
            resource_provider: ResourceProvider::new(server_port),
            prompt_provider: PromptProvider::new(),
        }
    }

    /// Test helper: call get_current_weather tool directly
    #[cfg(test)]
    pub async fn get_current_weather(
        &self,
        req: GetWeatherRequest,
    ) -> Result<CallToolResult, McpError> {
        self.get_current_weather_impl(Parameters(req)).await
    }

    /// Test helper: call get_forecast tool directly
    #[cfg(test)]
    pub async fn get_forecast(&self, req: GetForecastRequest) -> Result<CallToolResult, McpError> {
        self.get_forecast_impl(Parameters(req)).await
    }

    /// Test helper: call search_locations tool directly
    #[cfg(test)]
    pub async fn search_locations(
        &self,
        req: SearchLocationsRequest,
    ) -> Result<CallToolResult, McpError> {
        self.search_locations_impl(Parameters(req)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for WeatherTools {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Weather MCP server providing current weather, forecasts, and location search"
                    .into(),
            ),
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_prompts()
                .build(),
            ..Default::default()
        }
    }

    fn list_resources(
        &self,
        _request: Option<PaginatedRequestParam>,
        _context: RequestContext<rmcp::RoleServer>,
    ) -> impl std::future::Future<Output = Result<ListResourcesResult, McpError>> + Send + '_ {
        let resources = self
            .resource_provider
            .list_resources()
            .into_iter()
            .map(|r| Annotated { raw: r, annotations: None })
            .collect();
        std::future::ready(Ok(ListResourcesResult {
            resources,
            ..Default::default()
        }))
    }

    fn read_resource(
        &self,
        request: ReadResourceRequestParam,
        _context: RequestContext<rmcp::RoleServer>,
    ) -> impl std::future::Future<Output = Result<ReadResourceResult, McpError>> + Send + '_ {
        let result = match self.resource_provider.read_resource(&request.uri) {
            Some(contents) => Ok(ReadResourceResult {
                contents: vec![contents],
            }),
            None => Err(McpError::invalid_request(
                format!("resource not found: {}", request.uri),
                None,
            )),
        };
        std::future::ready(result)
    }

    fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParam>,
        _context: RequestContext<rmcp::RoleServer>,
    ) -> impl std::future::Future<Output = Result<ListPromptsResult, McpError>> + Send + '_ {
        std::future::ready(Ok(ListPromptsResult {
            prompts: self.prompt_provider.list_prompts(),
            ..Default::default()
        }))
    }

    fn get_prompt(
        &self,
        request: GetPromptRequestParam,
        _context: RequestContext<rmcp::RoleServer>,
    ) -> impl std::future::Future<Output = Result<GetPromptResult, McpError>> + Send + '_ {
        let args: HashMap<String, String> = request
            .arguments
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| {
                let s = match v {
                    serde_json::Value::String(s) => s,
                    other => other.to_string(),
                };
                (k, s)
            })
            .collect();

        let result = match self.prompt_provider.get_prompt(&request.name, &args) {
            Some(prompt) => Ok(prompt),
            None => Err(McpError::invalid_request(
                format!("prompt not found: {}", request.name),
                None,
            )),
        };
        std::future::ready(result)
    }
}

#[tool_router]
impl WeatherTools {
    #[tool(
        description = "Get current weather conditions for a city. Returns temperature, humidity, wind, and conditions."
    )]
    async fn get_current_weather_impl(
        &self,
        Parameters(req): Parameters<GetWeatherRequest>,
    ) -> Result<CallToolResult, McpError> {
        const TOOL_NAME: &str = "get_current_weather";

        // Record request payload size
        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "request", &req);

        // Validate input
        if req.city.trim().is_empty() {
            let result = ToolCallResult::error("VALIDATION_ERROR", "City is required");
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        if req.city.len() > MAX_INPUT_LEN {
            let result = ToolCallResult::error(
                "VALIDATION_ERROR",
                &format!("City name exceeds maximum length of {MAX_INPUT_LEN} characters"),
            );
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        let unit = if req.unit.eq_ignore_ascii_case("fahrenheit") {
            "fahrenheit"
        } else {
            "celsius"
        };

        let api_result = self
            .metrics
            .timed_async(TOOL_NAME, || async {
                self.client.get_current_weather(&req.city).await
            })
            .await;

        let result = match api_result {
            Ok(response) => {
                let weather = WeatherResult::from_response(response, unit);
                ToolCallResult::success(weather)
            }
            Err(e) => {
                self.metrics.record_tool_error(TOOL_NAME);
                tracing::error!(error = %e, city = %req.city, "weather API call failed");
                ToolCallResult::from_anyhow(e)
            }
        };

        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
        Ok(result)
    }

    #[tool(
        description = "Get weather forecast for a city. Returns daily forecasts with high/low temperatures and conditions."
    )]
    async fn get_forecast_impl(
        &self,
        Parameters(req): Parameters<GetForecastRequest>,
    ) -> Result<CallToolResult, McpError> {
        const TOOL_NAME: &str = "get_forecast";

        // Record request payload size
        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "request", &req);

        // Validate input
        if req.city.trim().is_empty() {
            let result = ToolCallResult::error("VALIDATION_ERROR", "City is required");
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        if req.city.len() > MAX_INPUT_LEN {
            let result = ToolCallResult::error(
                "VALIDATION_ERROR",
                &format!("City name exceeds maximum length of {MAX_INPUT_LEN} characters"),
            );
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        let days = req.days.clamp(1, 7);
        let unit = if req.unit.eq_ignore_ascii_case("fahrenheit") {
            "fahrenheit"
        } else {
            "celsius"
        };

        let api_result = self
            .metrics
            .timed_async(TOOL_NAME, || async {
                self.client.get_forecast(&req.city, days).await
            })
            .await;

        let result = match api_result {
            Ok(response) => {
                let forecast = ForecastResult::from_response(response, unit);
                ToolCallResult::success(forecast)
            }
            Err(e) => {
                self.metrics.record_tool_error(TOOL_NAME);
                tracing::error!(error = %e, city = %req.city, days = %days, "forecast API call failed");
                ToolCallResult::from_anyhow(e)
            }
        };

        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
        Ok(result)
    }

    #[tool(
        description = "Search for cities matching a query. Useful for finding exact city names or disambiguating locations."
    )]
    async fn search_locations_impl(
        &self,
        Parameters(req): Parameters<SearchLocationsRequest>,
    ) -> Result<CallToolResult, McpError> {
        const TOOL_NAME: &str = "search_locations";

        // Record request payload size
        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "request", &req);

        // Validate input
        if req.query.trim().is_empty() {
            let result = ToolCallResult::error("VALIDATION_ERROR", "Search query is required");
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        if req.query.len() < 2 {
            let result = ToolCallResult::error(
                "VALIDATION_ERROR",
                "Search query must be at least 2 characters",
            );
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        if req.query.len() > MAX_INPUT_LEN {
            let result = ToolCallResult::error(
                "VALIDATION_ERROR",
                &format!("Search query exceeds maximum length of {MAX_INPUT_LEN} characters"),
            );
            self.metrics
                .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
            return Ok(result);
        }

        let api_result = self
            .metrics
            .timed_async(TOOL_NAME, || async {
                self.client.search_locations(&req.query).await
            })
            .await;

        let result = match api_result {
            Ok(locations) => {
                let results: Vec<LocationResult> =
                    locations.into_iter().map(LocationResult::from).collect();
                ToolCallResult::success(results)
            }
            Err(e) => {
                self.metrics.record_tool_error(TOOL_NAME);
                tracing::error!(error = %e, query = %req.query, "location search failed");
                ToolCallResult::from_anyhow(e)
            }
        };

        self.metrics
            .record_payload_bytes_serializable(TOOL_NAME, "response", &result);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::WeatherClient;
    use crate::config::{CircuitBreakerConfig, WeatherConfig};
    use rmcp::model::RawContent;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path_regex},
    };

    fn weather_config(base_url: &str) -> WeatherConfig {
        WeatherConfig {
            url: base_url.to_string(),
            key: "test-key".to_string(),
            timeout_secs: 10,
            retry_max_attempts: 1,
            retry_min_wait_ms: 100,
            retry_max_wait_ms: 500,
            circuit_breaker: CircuitBreakerConfig {
                enabled: false, // Disable in tests to avoid state interference
                ..Default::default()
            },
        }
    }

    fn sample_weather_response() -> &'static str {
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
                "condition": { "text": "Partly cloudy", "icon": "//cdn.weatherapi.com/weather/64x64/day/116.png", "code": 1003 },
                "humidity": 76,
                "wind_kph": 15.1,
                "wind_mph": 9.4,
                "wind_dir": "SW",
                "pressure_mb": 1015.0,
                "feelslike_c": 11.0,
                "feelslike_f": 51.8,
                "uv": 3.0
            }
        }"#
    }

    fn sample_forecast_response() -> &'static str {
        r#"{
            "location": { "name": "London", "region": "City of London", "country": "UK", "lat": 51.52, "lon": -0.11, "localtime": "2024-01-15 14:30" },
            "forecast": {
                "forecastday": [
                    { "date": "2024-01-15", "day": { "maxtemp_c": 15.0, "mintemp_c": 8.0, "maxtemp_f": 59.0, "mintemp_f": 46.4, "avgtemp_c": 11.5, "avgtemp_f": 52.7, "maxwind_kph": 20.0, "maxwind_mph": 12.4, "totalprecip_mm": 0.0, "avghumidity": 70, "daily_chance_of_rain": 10, "condition": { "text": "Sunny", "icon": "//cdn.weatherapi.com/weather/64x64/day/113.png", "code": 1000 }, "uv": 4.0 } },
                    { "date": "2024-01-16", "day": { "maxtemp_c": 14.0, "mintemp_c": 7.0, "maxtemp_f": 57.2, "mintemp_f": 44.6, "avgtemp_c": 10.5, "avgtemp_f": 50.9, "maxwind_kph": 15.0, "maxwind_mph": 9.3, "totalprecip_mm": 2.0, "avghumidity": 75, "daily_chance_of_rain": 40, "condition": { "text": "Cloudy", "icon": "//cdn.weatherapi.com/weather/64x64/day/119.png", "code": 1006 }, "uv": 2.0 } }
                ]
            }
        }"#
    }

    fn sample_location_response() -> &'static str {
        r#"[
            { "id": 2801268, "name": "London", "region": "City of London", "country": "United Kingdom", "lat": 51.52, "lon": -0.11 },
            { "id": 315398, "name": "London", "region": "Ontario", "country": "Canada", "lat": 42.98, "lon": -81.25 }
        ]"#
    }

    async fn setup_mock_server() -> (MockServer, Arc<WeatherClient>) {
        let mock_server = MockServer::start().await;
        let config = weather_config(&mock_server.uri());
        let client = Arc::new(WeatherClient::new(&config).expect("client created"));
        (mock_server, client)
    }

    fn extract_json(result: CallToolResult) -> serde_json::Value {
        let content = result.content.first().expect("should have content");
        match &content.raw {
            RawContent::Text(text_content) => {
                serde_json::from_str(&text_content.text).expect("should be valid JSON")
            }
            _ => panic!("expected text content"),
        }
    }

    #[tokio::test]
    async fn get_current_weather_success() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/current.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetWeatherRequest {
            city: "London".to_string(),
            unit: "celsius".to_string(),
        };

        let result = tools.get_current_weather(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());
        assert_eq!(json["data"]["city"], "London");
        assert_eq!(json["data"]["temperature"], 12.5);
        assert_eq!(json["data"]["unit"], "°C");
    }

    #[tokio::test]
    async fn get_current_weather_fahrenheit() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/current.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_weather_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetWeatherRequest {
            city: "London".to_string(),
            unit: "fahrenheit".to_string(),
        };

        let result = tools.get_current_weather(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());
        assert_eq!(json["data"]["temperature"], 54.5);
        assert_eq!(json["data"]["unit"], "°F");
    }

    #[tokio::test]
    async fn get_current_weather_empty_city_returns_validation_error() {
        let (mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = GetWeatherRequest {
            city: "   ".to_string(),
            unit: "celsius".to_string(),
        };

        let result = tools.get_current_weather(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");

        // Verify no HTTP call was made
        assert_eq!(mock_server.received_requests().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn get_current_weather_too_long_city_returns_validation_error() {
        let (mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = GetWeatherRequest {
            city: "A".repeat(201),
            unit: "celsius".to_string(),
        };

        let result = tools.get_current_weather(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
        assert!(json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("maximum length"));

        assert_eq!(mock_server.received_requests().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn get_current_weather_api_error() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/current.json.*"))
            .respond_with(ResponseTemplate::new(400).set_body_string(
                r#"{"error":{"code":1006,"message":"No matching location found."}}"#,
            ))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetWeatherRequest {
            city: "InvalidCity123".to_string(),
            unit: "celsius".to_string(),
        };

        let result = tools.get_current_weather(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert!(json["error"]["message"].as_str().unwrap().contains("400"));
    }

    #[tokio::test]
    async fn get_forecast_success() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/forecast.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetForecastRequest {
            city: "London".to_string(),
            days: 3,
            unit: "celsius".to_string(),
        };

        let result = tools.get_forecast(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());
        assert_eq!(json["data"]["city"], "London");
        assert!(!json["data"]["forecasts"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn get_forecast_clamps_days_to_max() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/forecast.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetForecastRequest {
            city: "London".to_string(),
            days: 100, // Should be clamped to 7
            unit: "celsius".to_string(),
        };

        let result = tools.get_forecast(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn get_forecast_clamps_days_to_min() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/forecast.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_forecast_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = GetForecastRequest {
            city: "London".to_string(),
            days: 0, // Should be clamped to 1
            unit: "celsius".to_string(),
        };

        let result = tools.get_forecast(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn get_forecast_empty_city_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = GetForecastRequest {
            city: "".to_string(),
            days: 3,
            unit: "celsius".to_string(),
        };

        let result = tools.get_forecast(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
    }

    #[tokio::test]
    async fn get_forecast_too_long_city_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = GetForecastRequest {
            city: "B".repeat(201),
            days: 3,
            unit: "celsius".to_string(),
        };

        let result = tools.get_forecast(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
    }

    #[tokio::test]
    async fn search_locations_success() {
        let (mock_server, client) = setup_mock_server().await;

        Mock::given(method("GET"))
            .and(path_regex("/v1/search.json.*"))
            .respond_with(ResponseTemplate::new(200).set_body_string(sample_location_response()))
            .mount(&mock_server)
            .await;

        let tools = WeatherTools::new(client, 8181);
        let req = SearchLocationsRequest {
            query: "London".to_string(),
        };

        let result = tools.search_locations(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(json["success"].as_bool().unwrap());

        let locations = json["data"].as_array().unwrap();
        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0]["name"], "London");
    }

    #[tokio::test]
    async fn search_locations_empty_query_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = SearchLocationsRequest {
            query: "".to_string(),
        };

        let result = tools.search_locations(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
    }

    #[tokio::test]
    async fn search_locations_short_query_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = SearchLocationsRequest {
            query: "L".to_string(),
        };

        let result = tools.search_locations(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
        assert!(
            json["error"]["message"]
                .as_str()
                .unwrap()
                .contains("2 characters")
        );
    }

    #[tokio::test]
    async fn search_locations_whitespace_only_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = SearchLocationsRequest {
            query: "   ".to_string(),
        };

        let result = tools.search_locations(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
    }

    #[tokio::test]
    async fn search_locations_too_long_query_returns_validation_error() {
        let (_mock_server, client) = setup_mock_server().await;
        let tools = WeatherTools::new(client, 8181);

        let req = SearchLocationsRequest {
            query: "C".repeat(201),
        };

        let result = tools.search_locations(req).await;
        assert!(result.is_ok());

        let json = extract_json(result.unwrap());
        assert!(!json["success"].as_bool().unwrap());
        assert_eq!(json["error"]["code"], "VALIDATION_ERROR");
        assert!(json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("maximum length"));
    }
}
