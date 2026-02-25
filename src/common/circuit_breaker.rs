//! Circuit breaker pattern for resilient external service calls.
//!
//! States:
//! - CLOSED: Normal operation, requests pass through
//! - OPEN: Failing, requests rejected immediately
//! - HALF_OPEN: Testing recovery, limited requests allowed
//!
//! All mutable state is consolidated in a single `RwLock<Inner>` to
//! eliminate TOCTOU races between state reads and transitions.

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// Circuit breaker configuration.
#[derive(Debug, Clone)]
pub struct CircuitBreakerConfig {
    /// Minimum requests before evaluating failure ratio.
    pub request_volume_threshold: u64,
    /// Failure ratio threshold to trip the circuit (0.0 - 1.0).
    pub failure_ratio: f64,
    /// Duration to stay in OPEN state before transitioning to HALF_OPEN.
    pub delay: Duration,
    /// Number of test requests allowed in HALF_OPEN state.
    pub half_open_requests: u64,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            request_volume_threshold: 10,
            failure_ratio: 0.5,
            delay: Duration::from_secs(30),
            half_open_requests: 3,
        }
    }
}

/// Circuit breaker state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    /// Normal operation - requests pass through.
    Closed,
    /// Circuit tripped - requests rejected.
    Open,
    /// Testing recovery - limited requests allowed.
    HalfOpen,
}

impl std::fmt::Display for CircuitState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CircuitState::Closed => write!(f, "CLOSED"),
            CircuitState::Open => write!(f, "OPEN"),
            CircuitState::HalfOpen => write!(f, "HALF_OPEN"),
        }
    }
}

/// Error returned when circuit is open.
#[derive(Debug, Clone)]
pub struct CircuitOpenError {
    pub state: CircuitState,
    pub remaining_delay: Duration,
}

impl std::fmt::Display for CircuitOpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "circuit breaker is {} (retry in {:?})",
            self.state, self.remaining_delay
        )
    }
}

impl std::error::Error for CircuitOpenError {}

/// Consolidated mutable state — single lock eliminates TOCTOU races.
struct Inner {
    state: CircuitState,
    opened_at: Option<Instant>,
    successes: u64,
    failures: u64,
    half_open_attempts: u64,
}

impl Inner {
    fn new() -> Self {
        Self {
            state: CircuitState::Closed,
            opened_at: None,
            successes: 0,
            failures: 0,
            half_open_attempts: 0,
        }
    }

    fn total(&self) -> u64 {
        self.successes + self.failures
    }

    fn failure_ratio(&self) -> f64 {
        let total = self.total();
        if total == 0 {
            return 0.0;
        }
        self.failures as f64 / total as f64
    }

    fn reset_counters(&mut self) {
        self.successes = 0;
        self.failures = 0;
        self.half_open_attempts = 0;
    }
}

/// Thread-safe circuit breaker for protecting external service calls.
#[derive(Clone)]
pub struct CircuitBreaker {
    config: CircuitBreakerConfig,
    inner: Arc<RwLock<Inner>>,
}

impl CircuitBreaker {
    /// Create a new circuit breaker with the given configuration.
    pub fn new(config: CircuitBreakerConfig) -> Self {
        Self {
            config,
            inner: Arc::new(RwLock::new(Inner::new())),
        }
    }

    /// Get the current circuit state.
    pub async fn state(&self) -> CircuitState {
        self.inner.read().await.state
    }

    /// Check if a request should be allowed.
    /// Returns Ok(()) if allowed, Err(CircuitOpenError) if rejected.
    pub async fn allow_request(&self) -> Result<(), CircuitOpenError> {
        // Fast path: read lock for Closed state (most common case).
        {
            let inner = self.inner.read().await;
            if inner.state == CircuitState::Closed {
                return Ok(());
            }
        }

        // Slow path: write lock for Open/HalfOpen (state may change).
        let mut inner = self.inner.write().await;
        match inner.state {
            CircuitState::Closed => Ok(()),
            CircuitState::Open => {
                if let Some(opened_at) = inner.opened_at {
                    let elapsed = opened_at.elapsed();
                    if elapsed >= self.config.delay {
                        let prev = inner.state;
                        inner.state = CircuitState::HalfOpen;
                        inner.reset_counters();
                        tracing::info!(from = %prev, to = "HALF_OPEN", "circuit breaker state change");
                        Ok(())
                    } else {
                        Err(CircuitOpenError {
                            state: CircuitState::Open,
                            remaining_delay: self.config.delay - elapsed,
                        })
                    }
                } else {
                    Err(CircuitOpenError {
                        state: CircuitState::Open,
                        remaining_delay: self.config.delay,
                    })
                }
            }
            CircuitState::HalfOpen => {
                if inner.half_open_attempts < self.config.half_open_requests {
                    inner.half_open_attempts += 1;
                    Ok(())
                } else {
                    Err(CircuitOpenError {
                        state: CircuitState::HalfOpen,
                        remaining_delay: Duration::ZERO,
                    })
                }
            }
        }
    }

    /// Record a successful request.
    pub async fn record_success(&self) {
        let mut inner = self.inner.write().await;
        match inner.state {
            CircuitState::Closed => {
                inner.successes += 1;
            }
            CircuitState::HalfOpen => {
                inner.successes += 1;
                if inner.successes >= self.config.half_open_requests {
                    let prev = inner.state;
                    inner.state = CircuitState::Closed;
                    inner.opened_at = None;
                    inner.reset_counters();
                    tracing::info!(from = %prev, to = "CLOSED", "circuit breaker state change");
                }
            }
            CircuitState::Open => {}
        }
    }

    /// Record a failed request.
    pub async fn record_failure(&self) {
        let mut inner = self.inner.write().await;
        match inner.state {
            CircuitState::Closed => {
                inner.failures += 1;
                let total = inner.total();
                if total >= self.config.request_volume_threshold
                    && inner.failure_ratio() >= self.config.failure_ratio
                {
                    let prev = inner.state;
                    inner.state = CircuitState::Open;
                    inner.opened_at = Some(Instant::now());
                    inner.reset_counters();
                    tracing::warn!(from = %prev, to = "OPEN", "circuit breaker state change");
                }
            }
            CircuitState::HalfOpen => {
                let prev = inner.state;
                inner.state = CircuitState::Open;
                inner.opened_at = Some(Instant::now());
                inner.reset_counters();
                tracing::warn!(from = %prev, to = "OPEN", "circuit breaker state change");
            }
            CircuitState::Open => {}
        }
    }

    /// Execute a function with circuit breaker protection.
    pub async fn call<F, Fut, T, E>(&self, f: F) -> Result<T, CircuitBreakerError<E>>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T, E>>,
    {
        self.allow_request()
            .await
            .map_err(CircuitBreakerError::CircuitOpen)?;

        match f().await {
            Ok(result) => {
                self.record_success().await;
                Ok(result)
            }
            Err(e) => {
                self.record_failure().await;
                Err(CircuitBreakerError::ServiceError(e))
            }
        }
    }
}

/// Error type for circuit breaker protected calls.
#[derive(Debug)]
pub enum CircuitBreakerError<E> {
    /// Circuit is open, request rejected.
    CircuitOpen(CircuitOpenError),
    /// Underlying service error.
    ServiceError(E),
}

impl<E: std::fmt::Display> std::fmt::Display for CircuitBreakerError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CircuitBreakerError::CircuitOpen(e) => write!(f, "{e}"),
            CircuitBreakerError::ServiceError(e) => write!(f, "{e}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for CircuitBreakerError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CircuitBreakerError::CircuitOpen(e) => Some(e),
            CircuitBreakerError::ServiceError(e) => Some(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> CircuitBreakerConfig {
        CircuitBreakerConfig {
            request_volume_threshold: 3,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        }
    }

    // ==================== POSITIVE TESTS ====================

    #[tokio::test]
    async fn starts_in_closed_state() {
        let cb = CircuitBreaker::new(test_config());
        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn allows_requests_when_closed() {
        let cb = CircuitBreaker::new(test_config());
        assert!(cb.allow_request().await.is_ok());
    }

    #[tokio::test]
    async fn stays_closed_with_all_successes() {
        let cb = CircuitBreaker::new(test_config());

        // Many successful requests should keep circuit closed
        for _ in 0..100 {
            cb.record_success().await;
        }

        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn stays_closed_below_failure_ratio() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 10,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 4 failures, 6 successes = 40% failure rate < 50% threshold
        for _ in 0..4 {
            cb.record_failure().await;
        }
        for _ in 0..6 {
            cb.record_success().await;
        }

        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn call_returns_success_result() {
        let cb = CircuitBreaker::new(test_config());

        let result: Result<i32, CircuitBreakerError<&str>> =
            cb.call(|| async { Ok::<_, &str>(42) }).await;

        assert_eq!(result.unwrap(), 42);
    }

    #[tokio::test]
    async fn call_propagates_service_error() {
        let cb = CircuitBreaker::new(test_config());

        let result: Result<i32, CircuitBreakerError<&str>> =
            cb.call(|| async { Err::<i32, _>("service error") }).await;

        match result {
            Err(CircuitBreakerError::ServiceError(msg)) => assert_eq!(msg, "service error"),
            _ => panic!("expected ServiceError"),
        }
    }

    #[tokio::test]
    async fn recovers_after_delay_with_success() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 1,
        };
        let cb = CircuitBreaker::new(config);

        // Trip the circuit
        cb.record_failure().await;
        assert_eq!(cb.state().await, CircuitState::Open);

        // Wait for delay
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Execute successful request - should recover
        let result: Result<i32, CircuitBreakerError<&str>> =
            cb.call(|| async { Ok::<_, &str>(42) }).await;

        assert!(result.is_ok());
        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn half_open_requires_multiple_successes() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 3,
        };
        let cb = CircuitBreaker::new(config);

        // Trip and wait
        cb.record_failure().await;
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Transition to half-open
        cb.allow_request().await.unwrap();
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // First two successes - still half-open
        cb.record_success().await;
        assert_eq!(cb.state().await, CircuitState::HalfOpen);
        cb.record_success().await;
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // Third success - closes
        cb.record_success().await;
        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn default_config_has_sensible_values() {
        let config = CircuitBreakerConfig::default();

        assert_eq!(config.request_volume_threshold, 10);
        assert!((config.failure_ratio - 0.5).abs() < f64::EPSILON);
        assert_eq!(config.delay, Duration::from_secs(30));
        assert_eq!(config.half_open_requests, 3);
    }

    #[tokio::test]
    async fn circuit_breaker_is_clone() {
        let cb = CircuitBreaker::new(test_config());
        let cb_clone = cb.clone();

        // Both should share state
        cb.record_failure().await;
        cb.record_failure().await;
        cb_clone.record_failure().await;

        // Should be open via either reference
        assert_eq!(cb.state().await, CircuitState::Open);
        assert_eq!(cb_clone.state().await, CircuitState::Open);
    }

    // ==================== NEGATIVE TESTS ====================

    #[tokio::test]
    async fn trips_after_failure_threshold() {
        let cb = CircuitBreaker::new(test_config());

        // 3 failures out of 3 requests = 100% failure rate > 50%
        cb.record_failure().await;
        cb.record_failure().await;
        cb.record_failure().await;

        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn trips_at_exact_failure_ratio() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 4,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 2 failures, 2 successes = exactly 50% = trips (>= threshold)
        cb.record_success().await;
        cb.record_failure().await;
        cb.record_success().await;
        cb.record_failure().await;

        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn does_not_trip_below_volume_threshold() {
        let cb = CircuitBreaker::new(test_config());

        // 2 failures = 100% failure rate, but only 2 requests (below threshold of 3)
        cb.record_failure().await;
        cb.record_failure().await;

        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn rejects_requests_when_open() {
        let cb = CircuitBreaker::new(test_config());

        // Trip the circuit
        cb.record_failure().await;
        cb.record_failure().await;
        cb.record_failure().await;

        let result = cb.allow_request().await;
        assert!(result.is_err());

        let err = result.unwrap_err();
        assert_eq!(err.state, CircuitState::Open);
        assert!(err.remaining_delay > Duration::ZERO);
    }

    #[tokio::test]
    async fn rejects_before_delay_expires() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 1,
        };
        let cb = CircuitBreaker::new(config);

        // Trip the circuit
        cb.record_failure().await;

        // Immediately try - should reject
        let result = cb.allow_request().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn reopens_on_failure_in_half_open() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // Trip and wait
        cb.record_failure().await;
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Transition to half-open
        cb.allow_request().await.unwrap();
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // Failure should reopen immediately
        cb.record_failure().await;
        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn limits_half_open_requests() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // Trip and wait
        cb.record_failure().await;
        tokio::time::sleep(Duration::from_millis(20)).await;

        // First request transitions to half-open (doesn't count against limit)
        assert!(cb.allow_request().await.is_ok());
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // Next two requests allowed in half-open (counts against limit)
        assert!(cb.allow_request().await.is_ok());
        assert!(cb.allow_request().await.is_ok());

        // Fourth request rejected (limit of 2 reached)
        let result = cb.allow_request().await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().state, CircuitState::HalfOpen);
    }

    #[tokio::test]
    async fn call_rejects_when_open() {
        let cb = CircuitBreaker::new(test_config());

        // Trip the circuit
        cb.record_failure().await;
        cb.record_failure().await;
        cb.record_failure().await;

        let result: Result<i32, CircuitBreakerError<&str>> =
            cb.call(|| async { Ok::<_, &str>(42) }).await;

        assert!(matches!(result, Err(CircuitBreakerError::CircuitOpen(_))));
    }

    #[tokio::test]
    async fn call_trips_circuit_after_repeated_failures() {
        let cb = CircuitBreaker::new(test_config());

        // 3 failed calls should trip the circuit
        for _ in 0..3 {
            let _: Result<i32, CircuitBreakerError<&str>> =
                cb.call(|| async { Err::<i32, _>("error") }).await;
        }

        assert_eq!(cb.state().await, CircuitState::Open);

        // 4th call should be rejected without executing
        let result: Result<i32, CircuitBreakerError<&str>> =
            cb.call(|| async { Ok::<_, &str>(42) }).await;

        assert!(matches!(result, Err(CircuitBreakerError::CircuitOpen(_))));
    }

    #[tokio::test]
    async fn mixed_success_failure_eventually_trips() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 10,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 4 successes, 6 failures = 60% failure rate > 50%
        for _ in 0..4 {
            cb.record_success().await;
        }
        for _ in 0..6 {
            cb.record_failure().await;
        }

        assert_eq!(cb.state().await, CircuitState::Open);
    }

    // ==================== EDGE CASES ====================

    #[tokio::test]
    async fn high_failure_ratio_config() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 5,
            failure_ratio: 0.9,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 4 failures, 1 success = 80% < 90% - stays closed
        for _ in 0..4 {
            cb.record_failure().await;
        }
        cb.record_success().await;

        assert_eq!(cb.state().await, CircuitState::Closed);

        // One more failure makes it 5/6 = 83% still < 90%
        cb.record_failure().await;
        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn low_failure_ratio_config() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 5,
            failure_ratio: 0.2,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 4 successes first, then 1 failure = 20% = trips (>= 20%)
        // Note: threshold check only happens on failures, so failure must come
        // after volume threshold is met
        for _ in 0..4 {
            cb.record_success().await;
        }
        cb.record_failure().await;

        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn single_request_threshold() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 1,
        };
        let cb = CircuitBreaker::new(config);

        // Single failure trips immediately
        cb.record_failure().await;
        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn circuit_open_error_display() {
        let err = CircuitOpenError {
            state: CircuitState::Open,
            remaining_delay: Duration::from_secs(5),
        };

        let display = format!("{err}");
        assert!(display.contains("OPEN"));
        assert!(display.contains("5s"));
    }

    #[tokio::test]
    async fn circuit_state_display() {
        assert_eq!(format!("{}", CircuitState::Closed), "CLOSED");
        assert_eq!(format!("{}", CircuitState::Open), "OPEN");
        assert_eq!(format!("{}", CircuitState::HalfOpen), "HALF_OPEN");
    }

    #[tokio::test]
    async fn circuit_breaker_error_display() {
        let open_err: CircuitBreakerError<&str> =
            CircuitBreakerError::CircuitOpen(CircuitOpenError {
                state: CircuitState::Open,
                remaining_delay: Duration::from_secs(5),
            });
        assert!(format!("{open_err}").contains("OPEN"));

        let service_err: CircuitBreakerError<&str> =
            CircuitBreakerError::ServiceError("connection failed");
        assert!(format!("{service_err}").contains("connection failed"));
    }

    // ==================== CONCURRENT ACCESS ====================

    #[tokio::test]
    async fn concurrent_failures_trip_circuit() {
        let cb = CircuitBreaker::new(test_config());

        // Simulate concurrent failures
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let cb = cb.clone();
                tokio::spawn(async move {
                    cb.record_failure().await;
                })
            })
            .collect();

        for handle in handles {
            handle.await.unwrap();
        }

        // Should be open after concurrent failures
        assert_eq!(cb.state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn concurrent_mixed_requests() {
        let config = CircuitBreakerConfig {
            request_volume_threshold: 20,
            failure_ratio: 0.5,
            delay: Duration::from_millis(100),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // 10 concurrent successes
        let success_handles: Vec<_> = (0..10)
            .map(|_| {
                let cb = cb.clone();
                tokio::spawn(async move {
                    cb.record_success().await;
                })
            })
            .collect();

        // 15 concurrent failures (75% failure rate)
        let failure_handles: Vec<_> = (0..15)
            .map(|_| {
                let cb = cb.clone();
                tokio::spawn(async move {
                    cb.record_failure().await;
                })
            })
            .collect();

        for handle in success_handles {
            handle.await.unwrap();
        }
        for handle in failure_handles {
            handle.await.unwrap();
        }

        // Should be open due to high failure rate
        assert_eq!(cb.state().await, CircuitState::Open);
    }

    // ==================== TOCTOU STRESS TESTS ====================

    #[tokio::test]
    async fn concurrent_open_to_half_open_transition() {
        // Multiple tasks racing to transition Open → HalfOpen after delay.
        // With single lock, only one transition happens.
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 2,
        };
        let cb = CircuitBreaker::new(config);

        // Trip the circuit
        cb.record_failure().await;
        assert_eq!(cb.state().await, CircuitState::Open);

        // Wait for delay
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Race 20 tasks to transition Open → HalfOpen
        let handles: Vec<_> = (0..20)
            .map(|_| {
                let cb = cb.clone();
                tokio::spawn(async move { cb.allow_request().await })
            })
            .collect();

        let mut allowed = 0u64;
        let mut rejected = 0u64;
        for h in handles {
            match h.await.unwrap() {
                Ok(()) => allowed += 1,
                Err(_) => rejected += 1,
            }
        }

        // State should be HalfOpen (not some corrupted state)
        assert_eq!(cb.state().await, CircuitState::HalfOpen);
        // Exactly half_open_requests + 1 allowed (1 for the transition, 2 for attempts)
        assert_eq!(allowed, 3, "1 transition + 2 half_open_requests");
        assert_eq!(rejected, 17);
    }

    #[tokio::test]
    async fn concurrent_half_open_success_closes_exactly_once() {
        // Multiple tasks racing to close the circuit from HalfOpen.
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 1,
        };
        let cb = CircuitBreaker::new(config);

        // Trip → wait → half-open
        cb.record_failure().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        cb.allow_request().await.unwrap();
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // Race 10 tasks to record success (only first should close)
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let cb = cb.clone();
                tokio::spawn(async move { cb.record_success().await })
            })
            .collect();

        for h in handles {
            h.await.unwrap();
        }

        // Must be Closed — not stuck in HalfOpen or some broken state
        assert_eq!(cb.state().await, CircuitState::Closed);
    }

    #[tokio::test]
    async fn concurrent_record_failure_and_success_in_half_open() {
        // Race failure vs success in HalfOpen — must reach a valid state.
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(10),
            half_open_requests: 10,
        };
        let cb = CircuitBreaker::new(config);

        // Trip → wait → half-open
        cb.record_failure().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        cb.allow_request().await.unwrap();
        assert_eq!(cb.state().await, CircuitState::HalfOpen);

        // Race successes and failures
        let mut handles = Vec::new();
        for _ in 0..10 {
            let cb = cb.clone();
            handles.push(tokio::spawn(async move { cb.record_success().await }));
        }
        for _ in 0..5 {
            let cb = cb.clone();
            handles.push(tokio::spawn(async move { cb.record_failure().await }));
        }

        for h in handles {
            h.await.unwrap();
        }

        // Must be in a valid state (Open or Closed, depending on ordering)
        let state = cb.state().await;
        assert!(
            state == CircuitState::Open || state == CircuitState::Closed,
            "expected Open or Closed, got {state}"
        );
    }

    #[tokio::test]
    async fn rapid_trip_and_recover_cycle() {
        // Rapidly cycle through Closed → Open → HalfOpen → Closed
        let config = CircuitBreakerConfig {
            request_volume_threshold: 1,
            failure_ratio: 0.5,
            delay: Duration::from_millis(5),
            half_open_requests: 1,
        };
        let cb = CircuitBreaker::new(config);

        for _ in 0..50 {
            // Trip
            cb.record_failure().await;
            assert_eq!(cb.state().await, CircuitState::Open);

            // Wait for delay
            tokio::time::sleep(Duration::from_millis(10)).await;

            // Recover
            let result: Result<i32, CircuitBreakerError<&str>> =
                cb.call(|| async { Ok::<_, &str>(1) }).await;
            assert!(result.is_ok());
            assert_eq!(cb.state().await, CircuitState::Closed);
        }
    }
}
