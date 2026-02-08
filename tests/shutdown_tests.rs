//! Tests for shutdown signal handling (SIGINT).
//!
//! Tokio's signal handler intercepts SIGINT without terminating the
//! process, so we can safely send signals to ourselves in tests.
//! SIGTERM is tested in a separate binary to avoid signal cross-talk.

use std::time::Duration;
use tokio::time::timeout;

use rust_mcp_server::lifecycle::shutdown_signal;

#[tokio::test]
async fn shutdown_signal_completes_on_sigint() {
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        unsafe { libc::raise(libc::SIGINT) };
    });

    let result = timeout(Duration::from_secs(3), shutdown_signal()).await;
    assert!(result.is_ok(), "shutdown_signal should complete on SIGINT");
}
