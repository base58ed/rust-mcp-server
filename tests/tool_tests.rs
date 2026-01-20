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
    let result = ToolResult::<()>::error("VALIDATION_ERROR", "City is required");

    let json = result.to_json();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    assert_eq!(parsed["success"], false);
    assert!(parsed.get("data").is_none() || parsed["data"].is_null());
    assert_eq!(parsed["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(parsed["error"]["message"], "City is required");
}

#[test]
fn failure_validation_creates_correct_code() {
    let failure = Failure::validation("Invalid input");
    assert_eq!(failure.code, "VALIDATION_ERROR");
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
    assert_eq!(format!("{}", failure), "[VALIDATION_ERROR] Bad input");
}
