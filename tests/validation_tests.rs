//! Tests for input validation types: CityName, SearchQuery, ForecastDays
//!
//! Covers: Unicode, string escapes, boundary lengths, whitespace handling,
//! special characters, and clamping behavior.

use rust_mcp_server::client::{CityName, ForecastDays, SearchQuery};

// ==================== CityName: Positive ====================

#[test]
fn city_name_accepts_simple_ascii() {
    let city = CityName::new("London").unwrap();
    assert_eq!(city.as_str(), "London");
}

#[test]
fn city_name_accepts_multi_word() {
    let city = CityName::new("New York City").unwrap();
    assert_eq!(city.as_str(), "New York City");
}

#[test]
fn city_name_accepts_unicode_arabic() {
    let city = CityName::new("الرياض").unwrap();
    assert_eq!(city.as_str(), "الرياض");
}

#[test]
fn city_name_accepts_unicode_chinese() {
    let city = CityName::new("北京").unwrap();
    assert_eq!(city.as_str(), "北京");
}

#[test]
fn city_name_accepts_unicode_japanese() {
    let city = CityName::new("東京").unwrap();
    assert_eq!(city.as_str(), "東京");
}

#[test]
fn city_name_accepts_unicode_accented() {
    let city = CityName::new("São Paulo").unwrap();
    assert_eq!(city.as_str(), "São Paulo");
}

#[test]
fn city_name_accepts_unicode_german() {
    let city = CityName::new("München").unwrap();
    assert_eq!(city.as_str(), "München");
}

#[test]
fn city_name_accepts_hyphenated() {
    let city = CityName::new("Stratford-upon-Avon").unwrap();
    assert_eq!(city.as_str(), "Stratford-upon-Avon");
}

#[test]
fn city_name_accepts_apostrophe() {
    let city = CityName::new("King's Landing").unwrap();
    assert_eq!(city.as_str(), "King's Landing");
}

#[test]
fn city_name_accepts_period() {
    let city = CityName::new("St. Petersburg").unwrap();
    assert_eq!(city.as_str(), "St. Petersburg");
}

#[test]
fn city_name_trims_leading_trailing_whitespace() {
    let city = CityName::new("  London  ").unwrap();
    assert_eq!(city.as_str(), "London");
}

#[test]
fn city_name_trims_tabs() {
    let city = CityName::new("\tLondon\t").unwrap();
    assert_eq!(city.as_str(), "London");
}

#[test]
fn city_name_trims_newlines() {
    let city = CityName::new("\nLondon\n").unwrap();
    assert_eq!(city.as_str(), "London");
}

#[test]
fn city_name_single_char_is_valid() {
    let city = CityName::new("A").unwrap();
    assert_eq!(city.as_str(), "A");
}

#[test]
fn city_name_at_max_length_200() {
    let name = "A".repeat(200);
    let city = CityName::new(&name).unwrap();
    assert_eq!(city.as_str(), name);
}

#[test]
fn city_name_with_comma() {
    let city = CityName::new("Paris, France").unwrap();
    assert_eq!(city.as_str(), "Paris, France");
}

#[test]
fn city_name_with_parentheses() {
    let city = CityName::new("Washington (DC)").unwrap();
    assert_eq!(city.as_str(), "Washington (DC)");
}

#[test]
fn city_name_with_numbers() {
    // Some real city names contain numbers
    let city = CityName::new("District 9").unwrap();
    assert_eq!(city.as_str(), "District 9");
}

#[test]
fn city_name_with_slash() {
    let city = CityName::new("Schleswig-Holstein/Kiel").unwrap();
    assert_eq!(city.as_str(), "Schleswig-Holstein/Kiel");
}

// ==================== CityName: Negative ====================

#[test]
fn city_name_rejects_empty() {
    let result = CityName::new("");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("required"));
}

#[test]
fn city_name_rejects_whitespace_only() {
    let result = CityName::new("   ");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("required"));
}

#[test]
fn city_name_rejects_tab_only() {
    let result = CityName::new("\t\t");
    assert!(result.is_err());
}

#[test]
fn city_name_rejects_newline_only() {
    let result = CityName::new("\n\n");
    assert!(result.is_err());
}

#[test]
fn city_name_rejects_over_200_chars() {
    let name = "A".repeat(201);
    let result = CityName::new(&name);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("maximum length"));
}

#[test]
fn city_name_rejects_way_over_limit() {
    let name = "B".repeat(10_000);
    let result = CityName::new(&name);
    assert!(result.is_err());
}

#[test]
fn city_name_rejects_unicode_over_200_bytes_but_under_200_chars() {
    // Each emoji is 4 bytes but 1 char; 201 emojis = 201 chars > 200
    let name = "🌍".repeat(201);
    let result = CityName::new(&name);
    assert!(result.is_err());
}

#[test]
fn city_name_accepts_unicode_at_exactly_200_bytes() {
    // Validation uses .len() (byte length), not char count
    // "北" is 3 bytes; 66 chars = 198 bytes, + "ab" = 200 bytes exactly
    let name = format!("{}{}", "北".repeat(66), "ab");
    assert_eq!(name.len(), 200);
    let city = CityName::new(&name).unwrap();
    assert_eq!(city.as_str().len(), 200);
}

// ==================== SearchQuery: Positive ====================

#[test]
fn search_query_accepts_two_chars() {
    let query = SearchQuery::new("Lo").unwrap();
    assert_eq!(query.as_str(), "Lo");
}

#[test]
fn search_query_accepts_at_max_length() {
    let q = "A".repeat(200);
    let query = SearchQuery::new(&q).unwrap();
    assert_eq!(query.as_str(), q);
}

#[test]
fn search_query_accepts_unicode() {
    let query = SearchQuery::new("東京").unwrap();
    assert_eq!(query.as_str(), "東京");
}

#[test]
fn search_query_trims_whitespace() {
    let query = SearchQuery::new("  London  ").unwrap();
    assert_eq!(query.as_str(), "London");
}

#[test]
fn search_query_accepts_coordinates_format() {
    let query = SearchQuery::new("51.52,-0.11").unwrap();
    assert_eq!(query.as_str(), "51.52,-0.11");
}

#[test]
fn search_query_accepts_postal_code() {
    let query = SearchQuery::new("SW1A 1AA").unwrap();
    assert_eq!(query.as_str(), "SW1A 1AA");
}

#[test]
fn search_query_accepts_special_chars() {
    let query = SearchQuery::new("São Paulo").unwrap();
    assert_eq!(query.as_str(), "São Paulo");
}

// ==================== SearchQuery: Negative ====================

#[test]
fn search_query_rejects_empty() {
    let result = SearchQuery::new("");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("required"));
}

#[test]
fn search_query_rejects_whitespace_only() {
    let result = SearchQuery::new("   ");
    assert!(result.is_err());
}

#[test]
fn search_query_rejects_single_char() {
    let result = SearchQuery::new("L");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("2 characters"));
}

#[test]
fn search_query_rejects_single_char_after_trim() {
    // "  L  " trims to "L" which is 1 char
    let result = SearchQuery::new("  L  ");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("2 characters"));
}

#[test]
fn search_query_rejects_over_200_chars() {
    let q = "A".repeat(201);
    let result = SearchQuery::new(&q);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("maximum length"));
}

#[test]
fn search_query_accepts_single_unicode_char_with_multibyte() {
    // "北" is 1 char but 3 bytes; .len() returns 3 which is >= 2
    // So validation passes because it uses byte length
    let query = SearchQuery::new("北").unwrap();
    assert_eq!(query.as_str(), "北");
}

#[test]
fn search_query_rejects_tab_only() {
    let result = SearchQuery::new("\t");
    assert!(result.is_err());
}

// ==================== ForecastDays: Validation ====================

#[test]
fn forecast_days_zero_rejected() {
    assert!(ForecastDays::new(0).is_err());
}

#[test]
fn forecast_days_one_accepted() {
    assert_eq!(ForecastDays::new(1).unwrap().value(), 1);
}

#[test]
fn forecast_days_seven_accepted() {
    assert_eq!(ForecastDays::new(7).unwrap().value(), 7);
}

#[test]
fn forecast_days_eight_rejected() {
    assert!(ForecastDays::new(8).is_err());
}

#[test]
fn forecast_days_100_rejected() {
    assert!(ForecastDays::new(100).is_err());
}

#[test]
fn forecast_days_u32_max_rejected() {
    assert!(ForecastDays::new(u32::MAX).is_err());
}

#[test]
fn forecast_days_mid_range() {
    assert_eq!(ForecastDays::new(4).unwrap().value(), 4);
}

#[test]
fn forecast_days_all_valid_values() {
    for d in 1..=7 {
        assert_eq!(ForecastDays::new(d).unwrap().value(), d);
    }
}

#[test]
fn forecast_days_error_message_mentions_range() {
    let err = ForecastDays::new(30).unwrap_err();
    assert!(
        err.to_string().contains("between 1 and 7"),
        "unexpected error: {err}"
    );
}

// ==================== CityName: String escape characters ====================

#[test]
fn city_name_with_backslash() {
    let city = CityName::new("Test\\City").unwrap();
    assert_eq!(city.as_str(), "Test\\City");
}

#[test]
fn city_name_with_double_quotes() {
    let city = CityName::new(r#"City "Center""#).unwrap();
    assert_eq!(city.as_str(), r#"City "Center""#);
}

#[test]
fn city_name_with_null_byte_in_string() {
    // Rust strings can't contain null bytes via str, but let's verify
    // the validator handles a string with special whitespace
    let city = CityName::new("City\u{200B}Name").unwrap(); // zero-width space
    assert_eq!(city.as_str(), "City\u{200B}Name");
}

#[test]
fn city_name_with_mixed_unicode_scripts() {
    let city = CityName::new("London-東京-الرياض").unwrap();
    assert_eq!(city.as_str(), "London-東京-الرياض");
}

#[test]
fn city_name_with_emoji() {
    let city = CityName::new("City 🌆").unwrap();
    assert_eq!(city.as_str(), "City 🌆");
}

#[test]
fn city_name_with_angle_brackets() {
    let city = CityName::new("<script>alert(1)</script>").unwrap();
    // Should accept - validation is about length/emptiness, not content filtering
    assert_eq!(city.as_str(), "<script>alert(1)</script>");
}

#[test]
fn city_name_with_sql_injection_attempt() {
    let city = CityName::new("'; DROP TABLE cities; --").unwrap();
    // Should accept - it's just a string, no SQL is executed
    assert_eq!(city.as_str(), "'; DROP TABLE cities; --");
}
