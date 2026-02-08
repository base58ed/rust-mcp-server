mod common;

use rust_mcp_server::common::{Failure, ToolResult};

#[test]
fn tool_result_ok_serializes_correctly() {
    let result = ToolResult::ok(serde_json::json!({
        "city": "London",
        "temperature": 12.5
    }));

    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["success"], true);
    assert_eq!(parsed["data"]["city"], "London");
    assert_eq!(parsed["data"]["temperature"], 12.5);
    assert!(parsed.get("error").is_none() || parsed["error"].is_null());
}

#[test]
fn tool_result_error_serializes_correctly() {
    let result = ToolResult::<()>::error("VALIDATION", "City is required");

    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["success"], false);
    assert!(parsed.get("data").is_none() || parsed["data"].is_null());
    assert_eq!(parsed["error"]["code"], "VALIDATION");
    assert_eq!(parsed["error"]["message"], "City is required");
}

#[test]
fn failure_validation_creates_correct_code() {
    let failure = Failure::validation("Invalid input");
    assert_eq!(failure.code, "VALIDATION");
    assert_eq!(failure.message, "Invalid input");
}

#[test]
fn failure_not_found_creates_correct_code() {
    let failure = Failure::not_found("Resource missing");
    assert_eq!(failure.code, "NOT_FOUND");
}

#[test]
fn failure_api_error_creates_correct_code() {
    let failure = Failure::api_error("API failed");
    assert_eq!(failure.code, "API_ERROR");
}

#[test]
fn failure_with_cause_adds_cause() {
    let failure = Failure::api_error("Request failed").with_cause("Connection timeout");
    assert_eq!(failure.cause, Some("Connection timeout".to_string()));
}

#[test]
fn failure_display_formats_correctly() {
    let failure = Failure::validation("Bad input");
    assert_eq!(format!("{}", failure), "[VALIDATION] Bad input");
}

// ==================== Failure: All constructors ====================

#[test]
fn failure_timeout_creates_correct_code() {
    let failure = Failure::timeout("Request timed out");
    assert_eq!(failure.code, "TIMEOUT");
    assert_eq!(failure.message, "Request timed out");
    assert!(failure.cause.is_none());
}

#[test]
fn failure_internal_creates_correct_code() {
    let failure = Failure::internal("Unexpected error");
    assert_eq!(failure.code, "INTERNAL_ERROR");
    assert_eq!(failure.message, "Unexpected error");
}

#[test]
fn failure_new_with_custom_code() {
    let failure = Failure::new("RATE_LIMITED", "Too many requests");
    assert_eq!(failure.code, "RATE_LIMITED");
    assert_eq!(failure.message, "Too many requests");
    assert!(failure.cause.is_none());
}

#[test]
fn failure_with_cause_preserves_original_fields() {
    let failure = Failure::validation("Bad input").with_cause("field 'name' is empty");
    assert_eq!(failure.code, "VALIDATION");
    assert_eq!(failure.message, "Bad input");
    assert_eq!(failure.cause.as_deref(), Some("field 'name' is empty"));
}

#[test]
fn failure_chained_with_cause_overwrites_previous() {
    let failure = Failure::api_error("Failed")
        .with_cause("first cause")
        .with_cause("second cause");
    assert_eq!(failure.cause.as_deref(), Some("second cause"));
}

// ==================== Failure: Display and Error trait ====================

#[test]
fn failure_display_with_cause_does_not_include_cause() {
    let failure = Failure::api_error("Request failed").with_cause("timeout");
    // Display format is [CODE] message - cause is NOT in Display
    assert_eq!(format!("{}", failure), "[API_ERROR] Request failed");
}

#[test]
fn failure_implements_error_trait() {
    let failure = Failure::validation("test");
    let err: &dyn std::error::Error = &failure;
    assert!(err.source().is_none());
}

#[test]
fn failure_display_all_factory_methods() {
    assert!(format!("{}", Failure::validation("x")).starts_with("[VALIDATION]"));
    assert!(format!("{}", Failure::not_found("x")).starts_with("[NOT_FOUND]"));
    assert!(format!("{}", Failure::api_error("x")).starts_with("[API_ERROR]"));
    assert!(format!("{}", Failure::timeout("x")).starts_with("[TIMEOUT]"));
    assert!(format!("{}", Failure::internal("x")).starts_with("[INTERNAL_ERROR]"));
}

// ==================== Failure: String escapes and Unicode ====================

#[test]
fn failure_with_unicode_message() {
    let failure = Failure::validation("مدينة غير صالحة");
    assert_eq!(failure.message, "مدينة غير صالحة");
}

#[test]
fn failure_with_newlines_in_message() {
    let failure = Failure::api_error("line1\nline2\nline3");
    assert_eq!(failure.message, "line1\nline2\nline3");
    assert!(format!("{}", failure).contains("line1\nline2"));
}

#[test]
fn failure_with_special_json_chars_in_message() {
    let failure = Failure::validation(r#"field "name" has invalid value: "test""#);
    assert_eq!(failure.message, r#"field "name" has invalid value: "test""#);
}

#[test]
fn failure_with_backslashes_in_cause() {
    let failure = Failure::internal("error").with_cause("path: C:\\Users\\test");
    assert_eq!(failure.cause.as_deref(), Some("path: C:\\Users\\test"));
}

// ==================== Failure: Serialization ====================

#[test]
fn failure_serializes_without_cause() {
    let failure = Failure::validation("bad");
    let json = serde_json::to_string(&failure).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["code"], "VALIDATION");
    assert_eq!(parsed["message"], "bad");
    // cause should be absent (skip_serializing_if = None)
    assert!(parsed.get("cause").is_none());
}

#[test]
fn failure_serializes_with_cause() {
    let failure = Failure::api_error("fail").with_cause("timeout");
    let json = serde_json::to_string(&failure).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["code"], "API_ERROR");
    assert_eq!(parsed["message"], "fail");
    assert_eq!(parsed["cause"], "timeout");
}

#[test]
fn failure_serializes_json_special_chars_correctly() {
    let failure = Failure::validation("value contains \"quotes\" and \\backslash");
    let json = serde_json::to_string(&failure).unwrap();
    // Should be valid JSON
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["message"].as_str().unwrap().contains("\"quotes\""));
    assert!(parsed["message"].as_str().unwrap().contains("\\backslash"));
}

#[test]
fn failure_serializes_unicode_correctly() {
    let failure = Failure::validation("城市名无效: 北京🌍");
    let json = serde_json::to_string(&failure).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["message"], "城市名无效: 北京🌍");
}

#[test]
fn failure_serializes_empty_strings() {
    let failure = Failure::new("", "");
    let json = serde_json::to_string(&failure).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["code"], "");
    assert_eq!(parsed["message"], "");
}

// ==================== ToolResult: Edge cases ====================

#[test]
fn tool_result_ok_with_nested_json() {
    let result = ToolResult::ok(serde_json::json!({
        "nested": {
            "deep": {
                "value": [1, 2, 3]
            }
        }
    }));
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["success"].as_bool().unwrap());
    assert_eq!(parsed["data"]["nested"]["deep"]["value"][0], 1);
}

#[test]
fn tool_result_ok_with_empty_string_data() {
    let result = ToolResult::ok("");
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["success"].as_bool().unwrap());
    assert_eq!(parsed["data"], "");
}

#[test]
fn tool_result_ok_with_null_json_value() {
    let result = ToolResult::ok(serde_json::Value::Null);
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["success"].as_bool().unwrap());
}

#[test]
fn tool_result_ok_with_empty_array() {
    let result = ToolResult::ok(serde_json::json!([]));
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["success"].as_bool().unwrap());
    assert!(parsed["data"].as_array().unwrap().is_empty());
}

#[test]
fn tool_result_ok_with_large_number() {
    let result = ToolResult::ok(serde_json::json!({"value": i64::MAX}));
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["data"]["value"], i64::MAX);
}

#[test]
fn tool_result_ok_with_float_precision() {
    let result = ToolResult::ok(serde_json::json!({"temp": 12.345678901234}));
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!((parsed["data"]["temp"].as_f64().unwrap() - 12.345678901234).abs() < 1e-10);
}

#[test]
fn tool_result_ok_with_boolean() {
    let result = ToolResult::ok(true);
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed["success"].as_bool().unwrap());
    assert!(parsed["data"].as_bool().unwrap());
}

#[test]
fn tool_result_error_with_unicode_message() {
    let result = ToolResult::<()>::error("VALIDATION", "城市名称无效");
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(!parsed["success"].as_bool().unwrap());
    assert_eq!(parsed["error"]["message"], "城市名称无效");
}

#[test]
fn tool_result_error_with_json_special_chars() {
    let result = ToolResult::<()>::error("ERROR", "message with \"quotes\" and \\backslash");
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        parsed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("\"quotes\"")
    );
}

#[test]
fn tool_result_from_failure_preserves_all_fields() {
    let failure = Failure::api_error("API down").with_cause("connection refused");
    let result = ToolResult::<()>::from_failure(failure);
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert!(!parsed["success"].as_bool().unwrap());
    assert_eq!(parsed["error"]["code"], "API_ERROR");
    assert_eq!(parsed["error"]["message"], "API down");
    assert_eq!(parsed["error"]["cause"], "connection refused");
}

#[test]
fn tool_result_from_anyhow_creates_internal_error() {
    let err = anyhow::anyhow!("something went wrong");
    let result = ToolResult::<()>::from_anyhow(err);
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert!(!parsed["success"].as_bool().unwrap());
    assert_eq!(parsed["error"]["code"], "INTERNAL_ERROR");
    assert!(
        parsed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("something went wrong")
    );
}

#[test]
fn tool_result_from_anyhow_with_context() {
    let err = anyhow::anyhow!("root cause").context("higher level error");
    let result = ToolResult::<()>::from_anyhow(err);
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert!(!parsed["success"].as_bool().unwrap());
    assert!(
        parsed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("higher level error")
    );
}

#[test]
fn tool_result_json_with_string_containing_special_escapes() {
    let result = ToolResult::ok(serde_json::json!({
        "text": "line1\nline2\ttab\r\nwindows",
        "path": "C:\\Users\\test\\file.txt",
        "quote": "say \"hello\""
    }));
    let json = result.to_json();
    // Must be valid JSON
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        parsed["data"]["text"]
            .as_str()
            .unwrap()
            .contains("line1\nline2")
    );
    assert!(
        parsed["data"]["path"]
            .as_str()
            .unwrap()
            .contains("C:\\Users")
    );
    assert!(
        parsed["data"]["quote"]
            .as_str()
            .unwrap()
            .contains("\"hello\"")
    );
}

#[test]
fn tool_result_ok_with_emoji_data() {
    let result = ToolResult::ok(serde_json::json!({"weather": "☀️ Sunny", "city": "🗼 Tokyo"}));
    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(
        parsed["data"]["weather"]
            .as_str()
            .unwrap()
            .contains("Sunny")
    );
}
