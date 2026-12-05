//! The injected source of the current time. Nothing else may read the wall clock
//! (`clippy.toml` disallows `SystemTime::now`), so tests and fixtures can freeze it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::model::Instant;

/// Where "now" comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The operating system's clock.
    System,
    /// Always the given instant.
    Frozen(Instant),
}

impl Clock {
    pub fn now(self) -> Instant {
        match self {
            Self::System => system_now(),
            Self::Frozen(instant) => instant,
        }
    }
}

/// `instant` plus `duration`, saturating at the end of time.
pub fn after(instant: Instant, duration: Duration) -> Instant {
    Instant::from_unix_millis(instant.unix_millis().saturating_add(millis(duration)))
}

/// `instant` minus `duration`, saturating at the start of time.
pub fn before(instant: Instant, duration: Duration) -> Instant {
    Instant::from_unix_millis(instant.unix_millis().saturating_sub(millis(duration)))
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the system clock is the one place that reads the wall clock"
)]
fn system_now() -> Instant {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    Instant::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_clock_always_returns_its_instant() {
        let instant = Instant::from_unix_millis(1_764_892_800_000);
        let clock = Clock::Frozen(instant);
        assert_eq!(clock.now(), instant);
        assert_eq!(clock.now(), instant);
    }

    #[test]
    fn after_and_before_move_by_the_duration() {
        let instant = Instant::from_unix_millis(1_000);
        assert_eq!(
            after(instant, Duration::from_secs(2)),
            Instant::from_unix_millis(3_000)
        );
        assert_eq!(
            before(instant, Duration::from_millis(1_500)),
            Instant::from_unix_millis(-500)
        );
    }

    #[test]
    fn after_and_before_saturate() {
        let end = Instant::from_unix_millis(i64::MAX - 1);
        assert_eq!(
            after(end, Duration::from_secs(1)),
            Instant::from_unix_millis(i64::MAX)
        );
        assert_eq!(
            before(Instant::from_unix_millis(i64::MIN + 1), Duration::MAX),
            Instant::from_unix_millis(i64::MIN)
        );
    }

    #[test]
    fn system_clock_is_after_2026() {
        let start_of_2026 = Instant::from_unix_millis(1_767_225_600_000);
        assert!(Clock::System.now() > start_of_2026);
    }
}
