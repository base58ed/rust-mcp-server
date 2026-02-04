use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;

use crate::client::WeatherClient;

#[derive(Clone)]
pub struct HealthState {
    pub weather_client: Arc<WeatherClient>,
}

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub checks: HashMap<String, String>,
}

#[derive(Serialize)]
pub struct ReadyResponse {
    pub status: String,
    pub checks: HashMap<String, CheckResult>,
}

#[derive(Serialize)]
pub struct CheckResult {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub async fn health_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "UP".to_string(),
        checks: HashMap::from([("server".to_string(), "up".to_string())]),
    })
}

pub async fn live_handler() -> impl IntoResponse {
    (StatusCode::OK, "OK")
}

/// Startup probe handler for Kubernetes.
/// Returns OK once the server is running and accepting requests.
/// K8s uses this to know when to start liveness/readiness probes.
pub async fn startup_handler() -> impl IntoResponse {
    (StatusCode::OK, "OK")
}

pub async fn ready_handler(State(state): State<HealthState>) -> impl IntoResponse {
    match state.weather_client.health_check().await {
        Ok(latency) => {
            let response = ReadyResponse {
                status: "UP".to_string(),
                checks: HashMap::from([(
                    "weather_api".to_string(),
                    CheckResult {
                        status: "up".to_string(),
                        latency_ms: Some(latency),
                        error: None,
                    },
                )]),
            };
            (StatusCode::OK, Json(response))
        }
        Err(e) => {
            let response = ReadyResponse {
                status: "DOWN".to_string(),
                checks: HashMap::from([(
                    "weather_api".to_string(),
                    CheckResult {
                        status: "down".to_string(),
                        latency_ms: None,
                        error: Some(e.to_string()),
                    },
                )]),
            };
            (StatusCode::SERVICE_UNAVAILABLE, Json(response))
        }
    }
}
