use proptest::prelude::*;
use rust_mcp_server::common::{Failure, ToolResult, generate_trace_id};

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
        prop_assert!(result.success(), "Ok result must have success=true");
        prop_assert!(result.data().is_some(), "Ok result must have data");
        prop_assert!(result.failure().is_none(), "Ok result must not have error");
    }

    #[test]
    fn tool_result_error_always_has_success_false(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}"
    ) {
        let result = ToolResult::<()>::error(&code, &message);
        prop_assert!(!result.success(), "Error result must have success=false");
        prop_assert!(result.data().is_none(), "Error result must not have data");
        prop_assert!(result.failure().is_some(), "Error result must have error");

        let error = result.failure().unwrap();
        prop_assert_eq!(error.code(), &code);
        prop_assert_eq!(error.message(), &message);
    }

    #[test]
    fn failure_preserves_code_and_message(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}"
    ) {
        let failure = Failure::new(code.clone(), message.clone());
        prop_assert_eq!(failure.code(), &code);
        prop_assert_eq!(failure.message(), &message);
        prop_assert!(failure.cause().is_none());
    }

    #[test]
    fn failure_with_cause_preserves_all_fields(
        code in "[A-Z_]{3,20}",
        message in ".{1,100}",
        cause in ".{1,50}"
    ) {
        let failure = Failure::new(code.clone(), message.clone()).with_cause(cause.clone());
        prop_assert_eq!(failure.code(), &code);
        prop_assert_eq!(failure.message(), &message);
        prop_assert_eq!(failure.cause(), Some(cause.as_str()));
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
    use rust_mcp_server::client::TemperatureUnit;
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
            let result = WeatherResult::from_response(response, TemperatureUnit::Celsius);

            prop_assert_eq!(result.temperature, temp_c);
            prop_assert_eq!(result.unit, "°C");
            prop_assert_eq!(result.wind_unit, "km/h");
        }

        #[test]
        fn fahrenheit_conversion_uses_fahrenheit_values(temp_c in -50.0f64..50.0) {
            let temp_f = temp_c * 9.0 / 5.0 + 32.0;
            let response = make_weather_response(temp_c, temp_f);
            let result = WeatherResult::from_response(response, TemperatureUnit::Fahrenheit);

            prop_assert!((result.temperature - temp_f).abs() < 0.01);
            prop_assert_eq!(result.unit, "°F");
            prop_assert_eq!(result.wind_unit, "mph");
        }
    }
}

// ==================== Input validation properties ====================

mod validation_properties {
    use super::*;
    use rust_mcp_server::client::{CityName, ForecastDays, SearchQuery};

    proptest! {
        #[test]
        fn city_name_trims_whitespace(s in "\\s{0,5}[A-Za-z]{1,50}\\s{0,5}") {
            let result = CityName::new(&s);
            if let Ok(city) = result {
                // Trimmed result should have no leading/trailing whitespace
                prop_assert_eq!(city.as_str(), city.as_str().trim());
                prop_assert!(!city.as_str().is_empty());
            }
        }

        #[test]
        fn city_name_rejects_empty_after_trim(spaces in "\\s{1,20}") {
            let result = CityName::new(&spaces);
            prop_assert!(result.is_err(), "whitespace-only should be rejected");
        }

        #[test]
        fn city_name_rejects_over_200_chars(s in ".{201,300}") {
            // Only test if trimmed length is > 200
            if s.trim().len() > 200 {
                let result = CityName::new(&s);
                prop_assert!(result.is_err(), "should reject strings over 200 chars");
            }
        }

        #[test]
        fn city_name_accepts_valid_lengths(s in "[A-Za-z ]{1,200}") {
            if !s.trim().is_empty() && s.trim().len() <= 200 {
                let result = CityName::new(&s);
                prop_assert!(result.is_ok(), "should accept valid length string: {}", s);
            }
        }

        #[test]
        fn search_query_rejects_single_char_after_trim(c in "[A-Za-z]") {
            let result = SearchQuery::new(&c);
            prop_assert!(result.is_err(), "single char should be rejected: {}", c);
        }

        #[test]
        fn search_query_accepts_2_plus_chars(s in "[A-Za-z]{2,100}") {
            let result = SearchQuery::new(&s);
            prop_assert!(result.is_ok(), "2+ chars should be accepted: {}", s);
        }

        #[test]
        fn forecast_days_accepts_only_in_range(days in 0u32..1000) {
            match ForecastDays::new(days) {
                Ok(fd) => {
                    let value = fd.value();
                    prop_assert!((1..=7).contains(&value), "accepted value must be in 1..=7, got {}", value);
                    prop_assert!((1..=7).contains(&days), "days {} was accepted but is out of range", days);
                }
                Err(_) => {
                    prop_assert!(!(1..=7).contains(&days), "days {} was rejected but is in range", days);
                }
            }
        }
    }
}

// ==================== JSON serialization invariants ====================

mod json_invariants {
    use super::*;

    proptest! {
        #[test]
        fn failure_always_serializes_to_valid_json(
            code in "[A-Z_]{1,20}",
            message in ".*"
        ) {
            let failure = Failure::new(code, message);
            let json = serde_json::to_string(&failure);
            prop_assert!(json.is_ok(), "serialization should not fail");

            let parsed: Result<serde_json::Value, _> = serde_json::from_str(&json.unwrap());
            prop_assert!(parsed.is_ok(), "should produce valid JSON");
        }

        #[test]
        fn tool_result_error_always_valid_json(
            code in "[A-Z_]{1,20}",
            message in ".*"
        ) {
            let result = ToolResult::<()>::error(&code, &message);
            let json = result.to_json();
            let parsed: Result<serde_json::Value, _> = serde_json::from_str(&json);
            prop_assert!(parsed.is_ok(), "should produce valid JSON: {}", json);
        }

        #[test]
        fn failure_with_special_chars_serializes_safely(
            message in r#"["\\/\n\t\r]{1,50}"#
        ) {
            let failure = Failure::validation(&message);
            let json = serde_json::to_string(&failure).unwrap();
            let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(parsed["message"].as_str().unwrap(), &message);
        }

        #[test]
        fn tool_result_ok_string_always_valid_json(s in ".*") {
            let result = ToolResult::ok(s.clone());
            let json = result.to_json();
            let parsed: Result<serde_json::Value, _> = serde_json::from_str(&json);
            prop_assert!(parsed.is_ok(), "should produce valid JSON for input: {:?}", s);

            let parsed = parsed.unwrap();
            prop_assert_eq!(parsed["data"].as_str().unwrap(), &s);
        }
    }
}

// ==================== Circuit breaker properties ====================

mod circuit_breaker_properties {
    use super::*;
    use rust_mcp_server::common::{CircuitBreaker, CircuitBreakerConfig, CircuitState};
    use std::time::Duration;

    proptest! {
        #[test]
        fn circuit_breaker_always_starts_closed(
            threshold in 1u64..100,
            ratio in 0.1f64..1.0
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let config = CircuitBreakerConfig {
                    request_volume_threshold: threshold,
                    failure_ratio: ratio,
                    delay: Duration::from_millis(100),
                    half_open_requests: 1,
                };
                let cb = CircuitBreaker::new(config);
                prop_assert_eq!(cb.state().await, CircuitState::Closed);
                Ok(()) as Result<(), proptest::test_runner::TestCaseError>
            }).unwrap();
        }

        #[test]
        fn circuit_breaker_allows_when_closed(
            threshold in 1u64..100
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let config = CircuitBreakerConfig {
                    request_volume_threshold: threshold,
                    failure_ratio: 0.5,
                    delay: Duration::from_millis(100),
                    half_open_requests: 1,
                };
                let cb = CircuitBreaker::new(config);
                let result = cb.allow_request().await;
                prop_assert!(result.is_ok());
                Ok(()) as Result<(), proptest::test_runner::TestCaseError>
            }).unwrap();
        }
    }
}
