use rmcp::model::{RawResource, ResourceContents};
use serde::Serialize;

const SERVER_NAME: &str = "rust-mcp-server";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
pub struct ResourceProvider {
    server_port: u16,
}

impl ResourceProvider {
    pub fn new(server_port: u16) -> Self {
        Self { server_port }
    }

    pub fn list_resources(&self) -> Vec<RawResource> {
        vec![
            RawResource::new("config://server-info", "Server Information")
                .with_description("Server metadata and capabilities")
                .with_mime_type("application/json"),
            RawResource::new("docs://tools", "Tool Documentation")
                .with_description("Documentation for available tools")
                .with_mime_type("text/markdown"),
            RawResource::new("config://api-endpoints", "API Endpoints")
                .with_description("Integrated API endpoint registry")
                .with_mime_type("application/json"),
        ]
    }

    pub fn read_resource(&self, uri: &str) -> Option<ResourceContents> {
        match uri {
            "config://server-info" => Some(self.server_info_resource()),
            "docs://tools" => Some(self.tools_documentation_resource()),
            "config://api-endpoints" => Some(self.api_endpoints_resource()),
            _ => None,
        }
    }

    fn server_info_resource(&self) -> ResourceContents {
        let info = ServerInfo {
            name: SERVER_NAME.to_string(),
            version: SERVER_VERSION.to_string(),
            description: "Production-ready Rust MCP server with weather tools".to_string(),
            capabilities: vec![
                "tools".to_string(),
                "resources".to_string(),
                "prompts".to_string(),
            ],
            endpoints: ServerEndpoints {
                mcp: "/mcp".to_string(),
                health: "/health".to_string(),
                metrics: "/metrics".to_string(),
            },
            port: self.server_port,
        };

        let json = serde_json::to_string_pretty(&info)
            .unwrap_or_else(|e| format!(r#"{{"error":"serialization failed: {e}"}}"#));
        ResourceContents::text(json, "config://server-info")
    }

    fn tools_documentation_resource(&self) -> ResourceContents {
        let markdown = r#"# Weather Tools Documentation

## get_current_weather

Get current weather conditions for a city.

**Parameters:**
- `city` (string, required): City name (e.g., 'London', 'New York', 'Tokyo')
- `unit` (string, optional): Temperature unit - 'celsius' (default) or 'fahrenheit'

**Returns:**
- Temperature, humidity, wind speed/direction, conditions, UV index

**Example:**
```json
{
  "city": "London",
  "unit": "celsius"
}
```

---

## get_forecast

Get weather forecast for a city (up to 7 days).

**Parameters:**
- `city` (string, required): City name
- `days` (integer, optional): Number of days (1-7, default: 3)
- `unit` (string, optional): Temperature unit - 'celsius' (default) or 'fahrenheit'

**Returns:**
- Daily forecasts with high/low temperatures, conditions, rain chance

**Example:**
```json
{
  "city": "Tokyo",
  "days": 5,
  "unit": "fahrenheit"
}
```

---

## search_locations

Search for cities matching a query.

**Parameters:**
- `query` (string, required): Search query (minimum 2 characters)

**Returns:**
- List of matching locations with name, region, country, coordinates

**Example:**
```json
{
  "query": "San Fran"
}
```
"#;

        ResourceContents::text(markdown, "docs://tools")
    }

    fn api_endpoints_resource(&self) -> ResourceContents {
        let endpoints = ApiEndpoints {
            weather: ApiEndpoint {
                name: "WeatherAPI".to_string(),
                base_url: "https://api.weatherapi.com/v1".to_string(),
                endpoints: vec![
                    EndpointInfo {
                        path: "/current.json".to_string(),
                        method: "GET".to_string(),
                        description: "Get current weather".to_string(),
                    },
                    EndpointInfo {
                        path: "/forecast.json".to_string(),
                        method: "GET".to_string(),
                        description: "Get weather forecast".to_string(),
                    },
                    EndpointInfo {
                        path: "/search.json".to_string(),
                        method: "GET".to_string(),
                        description: "Search locations".to_string(),
                    },
                ],
            },
        };

        let json = serde_json::to_string_pretty(&endpoints)
            .unwrap_or_else(|e| format!(r#"{{"error":"serialization failed: {e}"}}"#));
        ResourceContents::text(json, "config://api-endpoints")
    }
}

trait RawResourceExt {
    fn with_description(self, desc: &str) -> Self;
    fn with_mime_type(self, mime: &str) -> Self;
}

impl RawResourceExt for RawResource {
    fn with_description(mut self, desc: &str) -> Self {
        self.description = Some(desc.to_string());
        self
    }

    fn with_mime_type(mut self, mime: &str) -> Self {
        self.mime_type = Some(mime.to_string());
        self
    }
}

#[derive(Serialize)]
struct ServerInfo {
    name: String,
    version: String,
    description: String,
    capabilities: Vec<String>,
    endpoints: ServerEndpoints,
    port: u16,
}

#[derive(Serialize)]
struct ServerEndpoints {
    mcp: String,
    health: String,
    metrics: String,
}

#[derive(Serialize)]
struct ApiEndpoints {
    weather: ApiEndpoint,
}

#[derive(Serialize)]
struct ApiEndpoint {
    name: String,
    base_url: String,
    endpoints: Vec<EndpointInfo>,
}

#[derive(Serialize)]
struct EndpointInfo {
    path: String,
    method: String,
    description: String,
}
