use std::time::{Duration, Instant};

/// Token bucket. A page that misbehaves cannot flood the app with requests.
#[derive(Debug)]
pub struct RateLimiter {
    burst: f64,
    per_second: f64,
    tokens: f64,
    last: Option<Instant>,
}

impl RateLimiter {
    pub fn new(burst: u32, every: Duration) -> Self {
        Self {
            burst: f64::from(burst),
            per_second: 1.0 / every.as_secs_f64(),
            tokens: f64::from(burst),
            last: None,
        }
    }

    pub fn allow(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last {
            let elapsed = now.saturating_duration_since(last).as_secs_f64();
            self.tokens = (self.tokens + elapsed * self.per_second).min(self.burst);
        }
        self.last = Some(now);
        let allowed = self.tokens >= 1.0;
        if allowed {
            self.tokens -= 1.0;
        }
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_a_burst_then_a_steady_rate() {
        let mut limit = RateLimiter::new(3, Duration::from_secs(2));
        let start = Instant::now();
        assert!((0..3).all(|_| limit.allow(start)));
        assert!(!limit.allow(start));
        assert!(!limit.allow(start + Duration::from_secs(1)));
        assert!(limit.allow(start + Duration::from_secs(3)));
        assert!(!limit.allow(start + Duration::from_secs(3)));
        let later = start + Duration::from_secs(600);
        assert!((0..3).all(|_| limit.allow(later)));
        assert!(!limit.allow(later));
    }
}
