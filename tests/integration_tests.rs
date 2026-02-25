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
    let provider = ResourceProvider::new(8181);
    let resources = provider.list_resources();

    assert_eq!(resources.len(), 3);

    let uris: Vec<_> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert!(uris.contains(&"config://server-info"));
    assert!(uris.contains(&"docs://tools"));
    assert!(uris.contains(&"config://api-endpoints"));
}

#[test]
fn resource_provider_reads_server_info() {
    let provider = ResourceProvider::new(8181);
    let content = provider.read_resource("config://server-info");

    assert!(content.is_some());
}

#[test]
fn resource_provider_returns_none_for_unknown_uri() {
    let provider = ResourceProvider::new(8181);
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
    use rust_mcp_server::client::TemperatureUnit;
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

    let result = WeatherResult::from_response(response.clone(), TemperatureUnit::Celsius);
    assert_eq!(result.temperature, 10.0);
    assert_eq!(result.unit, "°C");
    assert_eq!(result.wind_unit, "km/h");

    let result_f = WeatherResult::from_response(response, TemperatureUnit::Fahrenheit);
    assert_eq!(result_f.temperature, 50.0);
    assert_eq!(result_f.unit, "°F");
    assert_eq!(result_f.wind_unit, "mph");
}

#[test]
fn forecast_result_conversion() {
    use rust_mcp_server::client::TemperatureUnit;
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

    let result = ForecastResult::from_response(response, TemperatureUnit::Celsius);
    assert_eq!(result.city, "Paris");
    assert_eq!(result.forecasts.len(), 1);
    assert_eq!(result.forecasts[0].high, 12.0);
    assert_eq!(result.forecasts[0].low, 5.0);
    assert_eq!(result.forecasts[0].unit, "°C");
}

// ==================== Resource Provider: Content Validation ====================

#[test]
fn resource_server_info_contains_valid_json() {
    let provider = ResourceProvider::new(8181);
    let content = provider.read_resource("config://server-info").unwrap();
    let text = match content {
        rmcp::model::ResourceContents::TextResourceContents { text, .. } => text,
        _ => panic!("expected text content"),
    };
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(parsed["name"], "rust-mcp-server");
    assert!(parsed["version"].as_str().is_some());
    assert_eq!(parsed["port"], 8181);
    assert!(parsed["capabilities"].as_array().unwrap().len() >= 3);
    assert_eq!(parsed["endpoints"]["mcp"], "/mcp");
    assert_eq!(parsed["endpoints"]["health"], "/health");
    assert_eq!(parsed["endpoints"]["metrics"], "/metrics");
}

#[test]
fn resource_server_info_port_varies() {
    let provider_a = ResourceProvider::new(3000);
    let provider_b = ResourceProvider::new(9090);

    let content_a = provider_a.read_resource("config://server-info").unwrap();
    let content_b = provider_b.read_resource("config://server-info").unwrap();

    let text_a = match content_a {
        rmcp::model::ResourceContents::TextResourceContents { text, .. } => text,
        _ => panic!("expected text"),
    };
    let text_b = match content_b {
        rmcp::model::ResourceContents::TextResourceContents { text, .. } => text,
        _ => panic!("expected text"),
    };

    let parsed_a: serde_json::Value = serde_json::from_str(&text_a).unwrap();
    let parsed_b: serde_json::Value = serde_json::from_str(&text_b).unwrap();

    assert_eq!(parsed_a["port"], 3000);
    assert_eq!(parsed_b["port"], 9090);
}

#[test]
fn resource_tools_docs_contains_all_tool_names() {
    let provider = ResourceProvider::new(8181);
    let content = provider.read_resource("docs://tools").unwrap();
    let text = match content {
        rmcp::model::ResourceContents::TextResourceContents { text, .. } => text,
        _ => panic!("expected text content"),
    };

    assert!(text.contains("get_current_weather"));
    assert!(text.contains("get_forecast"));
    assert!(text.contains("search_locations"));
    assert!(text.contains("Parameters:"));
    assert!(text.contains("Returns:"));
    assert!(text.contains("Example:"));
}

#[test]
fn resource_api_endpoints_contains_valid_json() {
    let provider = ResourceProvider::new(8181);
    let content = provider.read_resource("config://api-endpoints").unwrap();
    let text = match content {
        rmcp::model::ResourceContents::TextResourceContents { text, .. } => text,
        _ => panic!("expected text content"),
    };
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(parsed["weather"]["name"], "WeatherAPI");
    let endpoints = parsed["weather"]["endpoints"].as_array().unwrap();
    assert_eq!(endpoints.len(), 3);

    let paths: Vec<&str> = endpoints
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"/current.json"));
    assert!(paths.contains(&"/forecast.json"));
    assert!(paths.contains(&"/search.json"));
}

#[test]
fn resource_provider_all_resources_have_metadata() {
    let provider = ResourceProvider::new(8181);
    let resources = provider.list_resources();

    for resource in &resources {
        assert!(!resource.uri.is_empty(), "URI should not be empty");
        assert!(!resource.name.is_empty(), "name should not be empty");
        assert!(
            resource.description.is_some(),
            "description should be set for {}",
            resource.uri
        );
        assert!(
            resource.mime_type.is_some(),
            "mime_type should be set for {}",
            resource.uri
        );
    }
}

#[test]
fn resource_provider_returns_none_for_similar_but_wrong_uri() {
    let provider = ResourceProvider::new(8181);
    assert!(provider.read_resource("config://server-infos").is_none());
    assert!(provider.read_resource("config://server_info").is_none());
    assert!(provider.read_resource("docs://tool").is_none());
    assert!(provider.read_resource("config://api-endpoint").is_none());
    assert!(provider.read_resource("").is_none());
}

// ==================== Prompt Provider: Content Validation ====================

#[test]
fn prompt_explain_code_with_all_args() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "python".to_string());
    args.insert("code".to_string(), "print('hello')".to_string());
    args.insert("audience".to_string(), "beginner".to_string());

    let result = provider.get_prompt("explain_code", &args);
    assert!(result.is_some());
    let prompt = result.unwrap();
    assert!(!prompt.messages.is_empty());
}

#[test]
fn prompt_explain_code_beginner_audience() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "python".to_string());
    args.insert("code".to_string(), "x = 1".to_string());
    args.insert("audience".to_string(), "beginner".to_string());

    let result = provider.get_prompt("explain_code", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("simple terms"));
}

#[test]
fn prompt_explain_code_expert_audience() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert("code".to_string(), "fn foo() {}".to_string());
    args.insert("audience".to_string(), "expert".to_string());

    let result = provider.get_prompt("explain_code", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("subtle implementation"));
}

#[test]
fn prompt_explain_code_default_audience() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert("code".to_string(), "fn foo() {}".to_string());
    // No audience argument - defaults to intermediate

    let result = provider.get_prompt("explain_code", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("Balance clarity"));
}

#[test]
fn prompt_debug_help_with_error() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert("code".to_string(), "fn main() { panic!() }".to_string());
    args.insert("error".to_string(), "thread 'main' panicked".to_string());

    let result = provider.get_prompt("debug_help", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("thread 'main' panicked"));
}

#[test]
fn prompt_debug_help_without_error() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert("code".to_string(), "fn foo() {}".to_string());
    // No error arg

    let result = provider.get_prompt("debug_help", &args).unwrap();
    assert!(!result.messages.is_empty());
}

#[test]
fn prompt_write_tests_with_framework() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "python".to_string());
    args.insert(
        "code".to_string(),
        "def add(a, b): return a + b".to_string(),
    );
    args.insert("framework".to_string(), "pytest".to_string());

    let result = provider.get_prompt("write_tests", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("pytest"));
}

#[test]
fn prompt_write_tests_without_framework() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "java".to_string());
    args.insert("code".to_string(), "void foo() {}".to_string());
    // No framework arg

    let result = provider.get_prompt("write_tests", &args).unwrap();
    assert!(!result.messages.is_empty());
}

#[test]
fn prompt_code_review_includes_code_in_output() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    args.insert(
        "code".to_string(),
        "fn complex_function() { /* logic */ }".to_string(),
    );

    let result = provider.get_prompt("code_review", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("complex_function"));
    assert!(text.contains("rust")); // language in code fence
}

#[test]
fn prompt_with_unicode_code() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "python".to_string());
    args.insert(
        "code".to_string(),
        "# 日本語コメント\nprint('こんにちは')".to_string(),
    );

    let result = provider.get_prompt("code_review", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("日本語コメント"));
}

#[test]
fn prompt_with_empty_code_still_returns() {
    let provider = PromptProvider::new();
    let mut args = HashMap::new();
    args.insert("language".to_string(), "rust".to_string());
    // No code arg - defaults to empty string

    let result = provider.get_prompt("code_review", &args);
    assert!(result.is_some());
}

#[test]
fn prompt_with_missing_language_uses_unknown() {
    let provider = PromptProvider::new();
    let args = HashMap::new();
    // No language, no code

    let result = provider.get_prompt("code_review", &args).unwrap();
    let msg = &result.messages[0];
    let text = match &msg.content {
        rmcp::model::PromptMessageContent::Text { text } => text,
        _ => panic!("expected text"),
    };
    assert!(text.contains("unknown"));
}

#[test]
fn prompt_all_prompts_have_descriptions() {
    let provider = PromptProvider::new();
    let prompts = provider.list_prompts();

    for prompt in &prompts {
        assert!(
            prompt.description.is_some(),
            "prompt {} should have a description",
            prompt.name
        );
        assert!(
            prompt.arguments.is_some(),
            "prompt {} should have arguments",
            prompt.name
        );
    }
}

#[test]
fn prompt_code_review_has_required_args() {
    let provider = PromptProvider::new();
    let prompts = provider.list_prompts();
    let code_review = prompts.iter().find(|p| p.name == "code_review").unwrap();
    let args = code_review.arguments.as_ref().unwrap();

    assert_eq!(args.len(), 2);
    assert!(
        args.iter()
            .any(|a| a.name == "language" && a.required == Some(true))
    );
    assert!(
        args.iter()
            .any(|a| a.name == "code" && a.required == Some(true))
    );
}

#[test]
fn prompt_explain_code_has_optional_audience() {
    let provider = PromptProvider::new();
    let prompts = provider.list_prompts();
    let explain = prompts.iter().find(|p| p.name == "explain_code").unwrap();
    let args = explain.arguments.as_ref().unwrap();

    let audience = args.iter().find(|a| a.name == "audience").unwrap();
    assert_eq!(audience.required, Some(false));
}

// ==================== Trace ID: Additional tests ====================

#[test]
fn trace_ids_are_all_unique() {
    let ids: Vec<_> = (0..100).map(|_| generate_trace_id()).collect();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(ids.len(), unique.len(), "all IDs should be unique");
}

#[test]
fn trace_id_contains_no_uppercase() {
    for _ in 0..100 {
        let id = generate_trace_id();
        assert_eq!(id, id.to_lowercase(), "hex should be lowercase");
    }
}
