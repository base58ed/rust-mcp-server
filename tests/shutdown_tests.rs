//! Tests for graceful shutdown

use rust_mcp_server::lifecycle::GracefulShutdown;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[test]
fn shutdown_executes_hooks_in_reverse_order() {
    let shutdown = GracefulShutdown::new();
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));

    let order1 = order.clone();
    shutdown.register("first", move || {
        order1.lock().unwrap().push(1);
    });

    let order2 = order.clone();
    shutdown.register("second", move || {
        order2.lock().unwrap().push(2);
    });

    let order3 = order.clone();
    shutdown.register("third", move || {
        order3.lock().unwrap().push(3);
    });

    shutdown.shutdown(Duration::from_secs(5));

    let result = order.lock().unwrap();
    // Hooks should execute in reverse order (LIFO)
    assert_eq!(*result, vec![3, 2, 1]);
}

#[test]
fn shutdown_sets_requested_flag() {
    let shutdown = GracefulShutdown::new();

    assert!(!shutdown.is_shutdown_requested());

    shutdown.shutdown(Duration::from_secs(5));

    assert!(shutdown.is_shutdown_requested());
}

#[test]
fn shutdown_only_runs_once() {
    let shutdown = GracefulShutdown::new();
    let counter = Arc::new(AtomicU32::new(0));

    let counter_clone = counter.clone();
    shutdown.register("increment", move || {
        counter_clone.fetch_add(1, Ordering::SeqCst);
    });

    // Call shutdown multiple times
    shutdown.shutdown(Duration::from_secs(5));
    shutdown.shutdown(Duration::from_secs(5));
    shutdown.shutdown(Duration::from_secs(5));

    // Hook should only execute once
    assert_eq!(counter.load(Ordering::SeqCst), 1);
}

#[test]
fn uptime_increases() {
    let shutdown = GracefulShutdown::new();

    let uptime1 = shutdown.uptime();
    std::thread::sleep(Duration::from_millis(10));
    let uptime2 = shutdown.uptime();

    assert!(uptime2 > uptime1);
}

#[test]
fn shutdown_with_no_hooks_succeeds() {
    let shutdown = GracefulShutdown::new();

    // Should not panic with no hooks
    shutdown.shutdown(Duration::from_secs(5));

    assert!(shutdown.is_shutdown_requested());
}

#[test]
fn shutdown_default_creates_new_instance() {
    let shutdown = GracefulShutdown::default();

    assert!(!shutdown.is_shutdown_requested());
    assert!(shutdown.uptime().as_nanos() > 0);
}
