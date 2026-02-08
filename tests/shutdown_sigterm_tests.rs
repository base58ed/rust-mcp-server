//! Tests for shutdown signal handling (SIGTERM).
//! Separate binary from SIGINT tests to avoid signal cross-talk.

#[cfg(unix)]
mod tests {
    use std::time::Duration;
    use tokio::time::timeout;

    use rust_mcp_server::lifecycle::shutdown_signal;

    #[tokio::test]
    async fn shutdown_signal_completes_on_sigterm() {
        tokio::spawn(async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            unsafe { libc::raise(libc::SIGTERM) };
        });

        let result = timeout(Duration::from_secs(3), shutdown_signal()).await;
        assert!(result.is_ok(), "shutdown_signal should complete on SIGTERM");
    }
}
