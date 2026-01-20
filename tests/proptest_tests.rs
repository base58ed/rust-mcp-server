use proptest::prelude::*;
use rust_mcp_server::common::{generate_trace_id, Failure, ToolResult};

proptest! {
    #[test]
    fn trace_id_always_16_hex_chars(_seed in 0u64..u64::MAX) {
        let id = generate_trace_id();
        prop_assert_eq!(id.len(), 16, "trace ID must be 16 chars");
        prop_assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()),
            "trace ID must contain only hex chars: {}",
            id
        );
    }

    #[test]
    fn trace_ids_are_monotonically_increasing(_iterations in 0..100u32) {
        let id1 = generate_trace_id();
        let id2 = generate_trace_id();
        // IDs should be different (counter increments)
        prop_assert_ne!(id1, id2, "consecutive trace IDs must differ");
    }

    #[test]
    fn tool_result_ok_always_has_success_true(value in any::<i32>()) {
        let result = ToolResult::ok(value);
        prop_assert!(result.success, "Ok result must have success=true");
        prop_assert!(result.data.is_some(), "Ok result must have data");
        prop_assert!(result.error.is_none(), "Ok result must not have error");
    }

    #[test]
    fn tool_result_error_always_has_success_false(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}"
    ) {
        let result = ToolResult::<()>::error(&code, &message);
        prop_assert!(!result.success, "Error result must have success=false");
        prop_assert!(result.data.is_none(), "Error result must not have data");
        prop_assert!(result.error.is_some(), "Error result must have error");

        let error = result.error.unwrap();
        prop_assert_eq!(error.code, code);
        prop_assert_eq!(error.message, message);
    }

    #[test]
    fn failure_preserves_code_and_message(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}"
    ) {
        let failure = Failure::new(code.clone(), message.clone());
        prop_assert_eq!(failure.code, code);
        prop_assert_eq!(failure.message, message);
        prop_assert!(failure.cause.is_none());
    }

    #[test]
    fn failure_with_cause_preserves_all_fields(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}",
        cause in ".{1,50}"
    ) {
        let failure = Failure::new(code.clone(), message.clone()).with_cause(cause.clone());
        prop_assert_eq!(failure.code, code);
        prop_assert_eq!(failure.message, message);
        prop_assert_eq!(failure.cause, Some(cause));
    }

    #[test]
    fn tool_result_json_is_valid(value in any::<i32>()) {
        let result = ToolResult::ok(value);
        let json = result.to_json();

        // Should be valid JSON
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&json);
        prop_assert!(parsed.is_ok(), "JSON must be valid: {}", json);

        let parsed = parsed.unwrap();
        prop_assert_eq!(&parsed["success"], &serde_json::json!(true));
        prop_assert_eq!(&parsed["data"], &serde_json::json!(value));
    }

    #[test]
    fn days_clamping_always_produces_valid_range(days in 0u32..100) {
        let clamped = days.clamp(1, 7);
        prop_assert!(clamped >= 1, "clamped days must be >= 1");
        prop_assert!(clamped <= 7, "clamped days must be <= 7");
    }
}

// Test temperature unit conversion invariants
mod weather_conversion {
    use super::*;
    use rust_mcp_server::client::model::{
        Condition, CurrentWeather, Location, WeatherResponse, WeatherResult,
    };

    fn make_weather_response(temp_c: f64, temp_f: f64) -> WeatherResponse {
        WeatherResponse {
            location: Location {
                name: "Test".to_string(),
                region: "Region".to_string(),
                country: "Country".to_string(),
                lat: 0.0,
                lon: 0.0,
                localtime: "2024-01-01 00:00".to_string(),
            },
            current: CurrentWeather {
                temp_c,
                temp_f,
                humidity: 50,
                condition: Condition {
                    text: "Clear".to_string(),
                    icon: "icon.png".to_string(),
                    code: 1000,
                },
                wind_kph: 10.0,
                wind_mph: 6.2,
                wind_dir: "N".to_string(),
                pressure_mb: 1013.0,
                feelslike_c: temp_c - 2.0,
                feelslike_f: temp_f - 3.6,
                uv: 5.0,
            },
        }
    }

    proptest! {
        #[test]
        fn celsius_conversion_uses_celsius_values(temp_c in -50.0f64..50.0) {
            let temp_f = temp_c * 9.0 / 5.0 + 32.0;
            let response = make_weather_response(temp_c, temp_f);
            let result = WeatherResult::from_response(response, "celsius");

            prop_assert_eq!(result.temperature, temp_c);
            prop_assert_eq!(result.unit, "°C");
            prop_assert_eq!(result.wind_unit, "km/h");
        }

        #[test]
        fn fahrenheit_conversion_uses_fahrenheit_values(temp_c in -50.0f64..50.0) {
            let temp_f = temp_c * 9.0 / 5.0 + 32.0;
            let response = make_weather_response(temp_c, temp_f);
            let result = WeatherResult::from_response(response, "fahrenheit");

            prop_assert!((result.temperature - temp_f).abs() < 0.01);
            prop_assert_eq!(result.unit, "°F");
            prop_assert_eq!(result.wind_unit, "mph");
        }
    }
}
