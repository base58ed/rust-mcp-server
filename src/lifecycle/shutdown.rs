use tokio::signal;

/// Wait for Ctrl+C or SIGTERM (Unix only). Resolves on receipt of either.
///
/// If signal-handler installation fails, logs at `error` level and falls back
/// to awaiting the other signal path; the function never panics. On non-Unix
/// platforms, only Ctrl+C is observed.
pub async fn shutdown_signal() {
    tracing::debug!("installing shutdown signal handlers");

    let ctrl_c = async {
        match signal::ctrl_c().await {
            Ok(()) => tracing::info!("received Ctrl+C signal"),
            Err(e) => {
                tracing::error!(error = %e, "failed to install Ctrl+C handler");
                std::future::pending::<()>().await
            }
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
                tracing::info!("received SIGTERM signal");
            }
            Err(e) => {
                tracing::error!(error = %e, "failed to install SIGTERM handler");
                std::future::pending::<()>().await
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}
