use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_TRACKED_KEYS: usize = 10_000;

/// In-memory failed-login limiter. Time is passed in so tests control the clock;
/// state is per process, which is acceptable for a single-instance deployment.
#[derive(Debug)]
pub struct LoginLimiter {
    max_failures: usize,
    window_secs: u64,
    failures: Mutex<HashMap<String, VecDeque<u64>>>,
}

impl LoginLimiter {
    pub fn new(max_failures: usize, window_secs: u64) -> Self {
        Self {
            max_failures,
            window_secs,
            failures: Mutex::new(HashMap::new()),
        }
    }

    pub fn standard() -> Self {
        Self::new(10, 15 * 60)
    }

    pub fn is_blocked(&self, key: &str, now: u64) -> bool {
        let mut map = self.lock();
        let Some(q) = map.get_mut(key) else {
            return false;
        };
        self.evict_old(q, now);
        let blocked = q.len() >= self.max_failures;
        if q.is_empty() {
            map.remove(key);
        }
        blocked
    }

    pub fn record_failure(&self, key: &str, now: u64) {
        let mut map = self.lock();
        if map.len() >= MAX_TRACKED_KEYS && !map.contains_key(key) {
            // Bound memory under key-spraying: drop every key whose window has fully expired.
            map.retain(|_, q| {
                q.back()
                    .is_some_and(|t| now.saturating_sub(*t) < self.window_secs)
            });
        }
        let q = map.entry(key.to_string()).or_default();
        self.evict_old(q, now);
        q.push_back(now);
    }

    pub fn clear(&self, key: &str) {
        self.lock().remove(key);
    }

    fn evict_old(&self, q: &mut VecDeque<u64>, now: u64) {
        while q
            .front()
            .is_some_and(|t| now.saturating_sub(*t) >= self.window_secs)
        {
            q.pop_front();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, VecDeque<u64>>> {
        // A poisoned lock only means another thread panicked mid-update; the data stays usable.
        self.failures.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_failures_within_window() {
        let l = LoginLimiter::new(3, 100);
        for t in 0..3 {
            assert!(!l.is_blocked("k", t));
            l.record_failure("k", t);
        }
        assert!(l.is_blocked("k", 3));
    }

    #[test]
    fn window_expiry_unblocks() {
        let l = LoginLimiter::new(2, 100);
        l.record_failure("k", 0);
        l.record_failure("k", 1);
        assert!(l.is_blocked("k", 50));
        assert!(!l.is_blocked("k", 101));
        assert!(!l.is_blocked("k", 200));
    }

    #[test]
    fn keys_are_independent_and_clear_resets() {
        let l = LoginLimiter::new(1, 100);
        l.record_failure("a", 0);
        assert!(l.is_blocked("a", 1));
        assert!(!l.is_blocked("b", 1));
        l.clear("a");
        assert!(!l.is_blocked("a", 1));
    }

    #[test]
    fn standard_is_ten_per_fifteen_minutes() {
        let l = LoginLimiter::standard();
        for _ in 0..9 {
            l.record_failure("k", 0);
        }
        assert!(!l.is_blocked("k", 1));
        l.record_failure("k", 1);
        assert!(l.is_blocked("k", 2));
        assert!(!l.is_blocked("k", 15 * 60 + 2));
    }
}
