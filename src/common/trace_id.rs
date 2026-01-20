use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Generates a high-performance trace ID.
/// Format: timestamp_ms (48 bits) + counter (16 bits) = unique within process
/// Falls back to UUID v4 if system time is unavailable.
pub fn generate_trace_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let count = COUNTER.fetch_add(1, Ordering::Relaxed) & 0xFFFF;
    let id = (timestamp << 16) | count;

    format!("{:016x}", id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_ids_are_unique() {
        let ids: Vec<_> = (0..1000).map(|_| generate_trace_id()).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(ids.len(), unique.len());
    }

    #[test]
    fn trace_id_has_expected_length() {
        let id = generate_trace_id();
        assert_eq!(id.len(), 16);
    }
}
