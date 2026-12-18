//! The per-member rate limit: a token bucket for each member, in memory.
//!
//! A bucket holds up to `burst` tokens and gains `per_second` of them each second; a call takes
//! one. The limiter reads no clock of its own: the caller passes the instant, so a test steps
//! time by adding to an `Instant` instead of sleeping.

#![cfg_attr(not(test), expect(dead_code, reason = "the tools take from it"))]

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config::RateLimit;

/// What a member's bucket holds, and since when.
struct Bucket {
    tokens: f64,
    at: Instant,
}

/// The buckets of every member that has made a call. They start full, and there is one per
/// member, so the map never grows past the number of members.
pub(crate) struct Limiter {
    per_second: f64,
    burst: f64,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl Limiter {
    /// A limiter with the configured rate. A burst of 0 would refuse every call, so it counts
    /// as 1.
    pub(crate) fn new(config: &RateLimit) -> Self {
        Self {
            per_second: f64::from(config.per_member_per_second),
            burst: f64::from(config.per_member_burst.max(1)),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Takes a token from `member`'s bucket at `now`. When it has none, says how long until it
    /// will have one (`None` if the rate is zero and it never will).
    pub(crate) fn take(&self, member: &str, now: Instant) -> Result<(), Option<Duration>> {
        // A panic while holding the lock leaves only counters behind: keep counting.
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let bucket = buckets.entry(member.to_owned()).or_insert(Bucket {
            tokens: self.burst,
            at: now,
        });
        let idle = now.saturating_duration_since(bucket.at).as_secs_f64();
        bucket.tokens = idle.mul_add(self.per_second, bucket.tokens).min(self.burst);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            return Ok(());
        }
        Err((self.per_second > 0.0)
            .then(|| Duration::from_secs_f64((1.0 - bucket.tokens) / self.per_second)))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Limiter;
    use crate::config::RateLimit;

    fn limiter(per_second: u32, burst: u32) -> Limiter {
        Limiter::new(&RateLimit {
            per_member_per_second: per_second,
            per_member_burst: burst,
        })
    }

    #[test]
    fn the_burst_is_allowed_and_the_next_call_is_refused() {
        let limiter = limiter(10, 3);
        let now = Instant::now();
        for _ in 0..3 {
            assert!(limiter.take("m_aaaaaa", now).is_ok());
        }
        assert!(limiter.take("m_aaaaaa", now).is_err());
    }

    #[test]
    fn a_refusal_says_how_long_until_a_token_is_back() {
        let limiter = limiter(10, 1);
        let now = Instant::now();
        limiter.take("m_aaaaaa", now).unwrap();
        let wait = limiter.take("m_aaaaaa", now).unwrap_err().unwrap();
        assert_eq!(wait, Duration::from_millis(100));
    }

    #[test]
    fn tokens_come_back_at_the_rate_and_never_past_the_burst() {
        let limiter = limiter(10, 2);
        let start = Instant::now();
        limiter.take("m_aaaaaa", start).unwrap();
        limiter.take("m_aaaaaa", start).unwrap();
        assert!(limiter.take("m_aaaaaa", start).is_err());

        // A tenth of a second is one token.
        let later = start + Duration::from_millis(100);
        assert!(limiter.take("m_aaaaaa", later).is_ok());
        assert!(limiter.take("m_aaaaaa", later).is_err());

        // A long rest fills the bucket to the burst and no further.
        let much_later = later + Duration::from_secs(3_600);
        assert!(limiter.take("m_aaaaaa", much_later).is_ok());
        assert!(limiter.take("m_aaaaaa", much_later).is_ok());
        assert!(limiter.take("m_aaaaaa", much_later).is_err());
    }

    #[test]
    fn each_member_has_its_own_bucket() {
        let limiter = limiter(1, 1);
        let now = Instant::now();
        assert!(limiter.take("m_aaaaaa", now).is_ok());
        assert!(limiter.take("m_aaaaaa", now).is_err());
        assert!(limiter.take("m_bbbbbb", now).is_ok());
    }

    #[test]
    fn a_rate_of_zero_never_refills() {
        let limiter = limiter(0, 1);
        let now = Instant::now();
        limiter.take("m_aaaaaa", now).unwrap();
        let later = now + Duration::from_secs(3_600);
        assert_eq!(limiter.take("m_aaaaaa", later), Err(None));
    }

    #[test]
    fn a_burst_of_zero_counts_as_one() {
        let limiter = limiter(1, 0);
        assert!(limiter.take("m_aaaaaa", Instant::now()).is_ok());
    }
}
