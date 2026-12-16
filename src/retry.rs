//! Retry policy for failed steps.

use std::time::Duration;

/// A retry policy: how many attempts a step gets and how long to wait between
/// them.
///
/// The default backoff doubles after each failed attempt. Set a multiplier of
/// `1` for a fixed delay, and a maximum delay to cap the growth.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use choreograph::Retry;
///
/// // Three attempts in total, waiting 100ms, then 200ms.
/// let policy = Retry::new(3)
///     .with_delay(Duration::from_millis(100))
///     .with_max_delay(Duration::from_secs(1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    max_attempts: u32,
    delay: Duration,
    multiplier: u32,
    max_delay: Option<Duration>,
}

impl Retry {
    /// Creates a policy with `max_attempts` total attempts, including the
    /// first one. Values below `1` are treated as `1`, which disables retries.
    ///
    /// The initial delay is zero and the backoff multiplies it by two.
    pub const fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts: if max_attempts == 0 { 1 } else { max_attempts },
            delay: Duration::ZERO,
            multiplier: 2,
            max_delay: None,
        }
    }

    /// Sets the delay before the first retry.
    #[must_use]
    pub const fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Sets the factor the delay grows by after each failed attempt.
    ///
    /// `1` keeps the delay fixed. Values below `1` are treated as `1`.
    #[must_use]
    pub const fn with_multiplier(mut self, multiplier: u32) -> Self {
        self.multiplier = if multiplier == 0 { 1 } else { multiplier };
        self
    }

    /// Caps the delay between retries.
    #[must_use]
    pub const fn with_max_delay(mut self, max_delay: Duration) -> Self {
        self.max_delay = Some(max_delay);
        self
    }

    pub(crate) fn max_attempts(self) -> u32 {
        self.max_attempts
    }

    /// The delay after `retry` failed attempts, before the next one.
    pub(crate) fn delay_for(self, retry: u32) -> Duration {
        let mut delay = self.delay;
        for _ in 0..retry {
            if self.multiplier == 1 || delay.is_zero() {
                break;
            }
            delay = delay.saturating_mul(self.multiplier);
            if self.max_delay.is_some_and(|max| delay >= max) {
                break;
            }
        }
        self.max_delay.map_or(delay, |max| delay.min(max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_clamps() {
        let policy = Retry::new(5)
            .with_delay(Duration::from_millis(100))
            .with_max_delay(Duration::from_millis(250));
        assert_eq!(policy.delay_for(0), Duration::from_millis(100));
        assert_eq!(policy.delay_for(1), Duration::from_millis(200));
        assert_eq!(policy.delay_for(2), Duration::from_millis(250));
        assert_eq!(policy.delay_for(9), Duration::from_millis(250));
    }

    #[test]
    fn a_multiplier_of_one_keeps_the_delay_fixed() {
        let policy = Retry::new(3)
            .with_delay(Duration::from_millis(50))
            .with_multiplier(1);
        assert_eq!(policy.delay_for(5), Duration::from_millis(50));
    }

    #[test]
    fn zero_attempts_is_one_attempt() {
        assert_eq!(Retry::new(0).max_attempts(), 1);
        assert_eq!(Retry::new(3).max_attempts(), 3);
    }
}
