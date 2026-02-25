use axum::{body::Body, http::Request};
use std::task::{Context, Poll};
use tower::{Layer, Service};

const API_KEY_HEADER: &str = "X-API-Key";

tokio::task_local! {
    static API_KEY_OVERRIDE: String;
}

/// Read the per-request API key override, if one was set by the middleware.
pub fn try_get_override() -> Option<String> {
    API_KEY_OVERRIDE.try_with(|k| k.clone()).ok()
}

/// Run a future with the given API key override set.
/// Used by the middleware layer and by integration tests.
pub async fn scope<F: std::future::Future>(key: &str, f: F) -> F::Output {
    API_KEY_OVERRIDE.scope(key.to_owned(), f).await
}

#[derive(Clone)]
pub struct ApiKeyLayer;

impl<S> Layer<S> for ApiKeyLayer {
    type Service = ApiKeyService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ApiKeyService { inner }
    }
}

pub fn api_key_layer() -> ApiKeyLayer {
    ApiKeyLayer
}

#[derive(Clone)]
pub struct ApiKeyService<S> {
    inner: S,
}

impl<S> Service<Request<Body>> for ApiKeyService<S>
where
    S: Service<Request<Body>> + Clone + Send + 'static,
    S::Future: Send,
    S::Response: Send,
    S::Error: Send,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let api_key = req
            .headers()
            .get(API_KEY_HEADER)
            .and_then(|v| v.to_str().ok())
            .filter(|s| !s.trim().is_empty())
            .map(String::from);

        let mut inner = self.inner.clone();

        match api_key {
            Some(key) => {
                Box::pin(async move {
                    API_KEY_OVERRIDE.scope(key, inner.call(req)).await
                })
            }
            None => Box::pin(async move { inner.call(req).await }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, Response};
    use tower::{Service, ServiceBuilder, ServiceExt};

    /// A simple service that captures the task_local API key override into a response header.
    #[derive(Clone)]
    struct CaptureSvc;

    impl Service<Request<Body>> for CaptureSvc {
        type Response = Response<Body>;
        type Error = std::convert::Infallible;
        type Future = std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
        >;

        fn poll_ready(
            &mut self,
            _cx: &mut Context<'_>,
        ) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _req: Request<Body>) -> Self::Future {
            Box::pin(async {
                let captured = try_get_override().unwrap_or_default();
                let mut resp = Response::new(Body::empty());
                resp.headers_mut().insert(
                    "X-Captured-Key",
                    captured.parse().unwrap_or_else(|_| "".parse().unwrap()),
                );
                Ok(resp)
            })
        }
    }

    async fn build_and_call(
        header_value: Option<&str>,
    ) -> Response<Body> {
        let mut svc = ServiceBuilder::new()
            .layer(api_key_layer())
            .service(CaptureSvc);

        let mut builder = Request::builder().uri("/test").method("GET");
        if let Some(val) = header_value {
            builder = builder.header(API_KEY_HEADER, val);
        }
        let req = builder.body(Body::empty()).unwrap();

        svc.ready().await.unwrap().call(req).await.unwrap()
    }

    #[tokio::test]
    async fn header_present_sets_task_local() {
        let resp = build_and_call(Some("my-secret-key")).await;
        assert_eq!(
            resp.headers().get("X-Captured-Key").unwrap().to_str().unwrap(),
            "my-secret-key"
        );
    }

    #[tokio::test]
    async fn header_absent_leaves_task_local_unset() {
        let resp = build_and_call(None).await;
        assert_eq!(
            resp.headers().get("X-Captured-Key").unwrap().to_str().unwrap(),
            ""
        );
    }

    #[tokio::test]
    async fn empty_header_treated_as_absent() {
        let resp = build_and_call(Some("")).await;
        assert_eq!(
            resp.headers().get("X-Captured-Key").unwrap().to_str().unwrap(),
            ""
        );
    }

    #[tokio::test]
    async fn whitespace_only_header_treated_as_absent() {
        let resp = build_and_call(Some("   ")).await;
        assert_eq!(
            resp.headers().get("X-Captured-Key").unwrap().to_str().unwrap(),
            ""
        );
    }
}
