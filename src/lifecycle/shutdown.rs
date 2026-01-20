use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::signal;

type ShutdownHandler = Box<dyn FnOnce() + Send>;

struct ShutdownHook {
    name: String,
    handler: ShutdownHandler,
}

pub struct GracefulShutdown {
    hooks: Mutex<Vec<ShutdownHook>>,
    shutdown_requested: AtomicBool,
    start_time: Instant,
}

impl GracefulShutdown {
    pub fn new() -> Self {
        Self {
            hooks: Mutex::new(Vec::new()),
            shutdown_requested: AtomicBool::new(false),
            start_time: Instant::now(),
        }
    }

    pub fn register(&self, name: &str, handler: impl FnOnce() + Send + 'static) {
        let mut hooks = self
            .hooks
            .lock()
            .expect("shutdown hooks mutex poisoned");
        hooks.push(ShutdownHook {
            name: name.to_string(),
            handler: Box::new(handler),
        });
        tracing::debug!(hook = %name, "registered shutdown hook");
    }

    pub fn is_shutdown_requested(&self) -> bool {
        self.shutdown_requested.load(Ordering::SeqCst)
    }

    pub fn uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    pub fn shutdown(&self, timeout: Duration) {
        if self
            .shutdown_requested
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            tracing::warn!("shutdown already in progress");
            return;
        }

        let uptime = self.uptime();
        tracing::info!(
            uptime_secs = %uptime.as_secs(),
            timeout_secs = %timeout.as_secs(),
            "initiating graceful shutdown"
        );

        let hooks: Vec<_> = {
            let mut guard = self
                .hooks
                .lock()
                .expect("shutdown hooks mutex poisoned");
            guard.drain(..).rev().collect()
        };

        let deadline = Instant::now() + timeout;

        for hook in hooks {
            if Instant::now() > deadline {
                tracing::warn!(hook = %hook.name, "shutdown timeout exceeded, skipping remaining hooks");
                break;
            }

            tracing::info!(hook = %hook.name, "executing shutdown hook");
            let start = Instant::now();
            (hook.handler)();
            tracing::info!(
                hook = %hook.name,
                elapsed_ms = %start.elapsed().as_millis(),
                "shutdown hook completed"
            );
        }

        tracing::info!("graceful shutdown complete");
    }
}

impl Default for GracefulShutdown {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("received Ctrl+C signal");
        }
        _ = terminate => {
            tracing::info!("received SIGTERM signal");
        }
    }
}
