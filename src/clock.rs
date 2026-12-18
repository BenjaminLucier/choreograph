//! The time, injected so nothing reads it behind a test's back.
//!
//! logos-shared's `Clock` is a git dependency, which a crates.io crate can't have, so this is the
//! small version of it. Repositories take the time as a value; only the code that owns the
//! transaction asks a `Clock` for it.

use jiff::Timestamp;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Clock {
    System,
    /// Always the same instant. Tests only; the binary has no way to ask for it yet.
    #[cfg(test)]
    Frozen(Timestamp),
}

impl Clock {
    /// The current instant, to the millisecond: the precision the database keeps is the
    /// precision tests can compare.
    pub(crate) fn now(self) -> Timestamp {
        match self {
            Self::System => {
                let now = Timestamp::now();
                Timestamp::from_millisecond(now.as_millisecond()).unwrap_or(now)
            }
            #[cfg(test)]
            Self::Frozen(at) => at,
        }
    }
}

#[cfg(test)]
impl Clock {
    /// A clock stopped at `instant`, such as `2026-12-17T10:00:00Z`.
    pub(crate) fn frozen(instant: &str) -> Self {
        Self::Frozen(instant.parse().expect("a test's instant is valid"))
    }
}

#[cfg(test)]
mod tests {
    use super::Clock;

    #[test]
    fn a_frozen_clock_always_reads_the_same_instant() {
        let clock = Clock::frozen("2026-12-17T10:00:00Z");
        assert_eq!(clock.now(), clock.now());
        assert_eq!(clock.now().to_string(), "2026-12-17T10:00:00Z");
    }

    #[test]
    fn the_system_clock_has_no_sub_millisecond_part() {
        let now = Clock::System.now();
        assert_eq!(now.subsec_nanosecond() % 1_000_000, 0);
    }
}
