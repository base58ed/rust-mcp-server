//! Optional client authentication via the `X-API-Key` header.
//!
//! When `auth.enabled = true` in config, every incoming HTTP request must
//! carry an `X-API-Key` header whose value matches one of the configured
//! `allowed_keys`. Missing or non-matching keys get a `401 Unauthorized`.
//!
//! When `auth.enabled = false` (the default, appropriate for local dev),
//! the middleware is a no-op — requests pass through untouched.
//!
//! This gates access to **our** MCP server. It is entirely independent of
//! the API key we use for outbound calls to the upstream weather API
//! (`weather.key` / `WEATHER_API_KEY`).
//!
//! ## Comparison is constant-time
//!
//! Per-key byte comparison uses `subtle::ConstantTimeEq` so an attacker
//! cannot learn valid key prefixes via timing side-channels. The outer
//! iteration over the allowlist is not constant-time; valid-key count is
//! not considered a secret.

use std::sync::Arc;

use axum::{
    Extension,
    extract::Request,
    http::{HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use subtle::ConstantTimeEq;

use crate::config::AuthConfig;

pub const API_KEY_HEADER: &str = "X-API-Key";

/// Shared auth state plumbed into the middleware via an `Extension`.
#[derive(Clone)]
pub struct AuthState {
    enabled: bool,
    allowed_keys: Arc<Vec<String>>,
}

impl AuthState {
    pub fn from_config(config: &AuthConfig) -> Self {
        Self {
            enabled: config.enabled,
            allowed_keys: Arc::new(config.allowed_keys.clone()),
        }
    }
}

/// Return an axum middleware function + its state, ready to attach via
/// `.layer(Extension(state))` + `.layer(from_fn(auth_middleware))`.
pub fn auth_extension(config: &AuthConfig) -> Extension<AuthState> {
    Extension(AuthState::from_config(config))
}

/// Axum middleware that enforces `X-API-Key` when enabled.
pub async fn auth_middleware(
    Extension(state): Extension<AuthState>,
    request: Request,
    next: Next,
) -> Response {
    if !state.enabled {
        return next.run(request).await;
    }

    let header_value = request
        .headers()
        .get(API_KEY_HEADER)
        .and_then(|v| v.to_str().ok());

    match header_value {
        Some(key) if is_valid_key(key, &state.allowed_keys) => {
            tracing::debug!("auth: valid X-API-Key");
            next.run(request).await
        }
        Some(_) => {
            tracing::warn!("auth: rejected invalid X-API-Key");
            unauthorized("invalid X-API-Key")
        }
        None => {
            tracing::warn!("auth: rejected request missing X-API-Key");
            unauthorized("missing X-API-Key")
        }
    }
}

fn is_valid_key(incoming: &str, allowed: &[String]) -> bool {
    let incoming = incoming.as_bytes();
    // Per-entry constant-time compare; short-circuit outer loop on match.
    allowed
        .iter()
        .any(|k| bool::from(k.as_bytes().ct_eq(incoming)))
}

fn unauthorized(reason: &str) -> Response {
    let body = format!("Unauthorized: {reason}");
    let mut response = (StatusCode::UNAUTHORIZED, body).into_response();
    // WWW-Authenticate is the standard challenge header for 401.
    response
        .headers_mut()
        .insert("WWW-Authenticate", HeaderValue::from_static("APIKey"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::Request, middleware, routing::get};
    use tower::ServiceExt;

    fn test_router(state: AuthState) -> Router {
        Router::new()
            .route("/ping", get(|| async { "pong" }))
            .layer(middleware::from_fn(auth_middleware))
            .layer(Extension(state))
    }

    async fn call(router: Router, header: Option<&str>) -> (StatusCode, String) {
        let mut req = Request::builder().uri("/ping").method("GET");
        if let Some(value) = header {
            req = req.header(API_KEY_HEADER, value);
        }
        let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        let body_bytes = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
        (status, String::from_utf8(body_bytes.to_vec()).unwrap())
    }

    fn state(enabled: bool, keys: &[&str]) -> AuthState {
        AuthState {
            enabled,
            allowed_keys: Arc::new(keys.iter().map(|s| s.to_string()).collect()),
        }
    }

    #[tokio::test]
    async fn disabled_passes_through_without_header() {
        let (status, body) = call(test_router(state(false, &[])), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "pong");
    }

    #[tokio::test]
    async fn disabled_passes_through_with_any_header() {
        let (status, _) = call(test_router(state(false, &["real-key"])), Some("nonsense")).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn enabled_rejects_missing_header() {
        let (status, body) = call(test_router(state(true, &["real-key"])), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.contains("missing"));
    }

    #[tokio::test]
    async fn enabled_rejects_empty_header() {
        let (status, body) = call(test_router(state(true, &["real-key"])), Some("")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.contains("invalid"));
    }

    #[tokio::test]
    async fn enabled_rejects_unknown_key() {
        let (status, body) =
            call(test_router(state(true, &["real-key"])), Some("wrong-key")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.contains("invalid"));
    }

    #[tokio::test]
    async fn enabled_accepts_valid_key() {
        let (status, body) =
            call(test_router(state(true, &["real-key"])), Some("real-key")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "pong");
    }

    #[tokio::test]
    async fn enabled_accepts_any_listed_key() {
        let keys = ["alice", "bob", "carol"];
        for k in keys {
            let (status, _) = call(test_router(state(true, &keys)), Some(k)).await;
            assert_eq!(status, StatusCode::OK, "key {k} should be accepted");
        }
    }

    #[tokio::test]
    async fn unauthorized_response_has_www_authenticate_header() {
        let router = test_router(state(true, &["real-key"]));
        let res = router
            .oneshot(Request::builder().uri("/ping").method("GET").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(res.headers().get("WWW-Authenticate").unwrap(), "APIKey");
    }
}
