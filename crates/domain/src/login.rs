//! Logins: the record of a signed-in browser (Auth and sign-up, #14). Never
//! called a session, which is training.
//!
//! A Login lives [`LOGIN_LIFETIME`] from when it was last extended, and is
//! extended at most once every [`EXTEND_EVERY`] while it's used. Both times come
//! from our [`Clock`](crate::clock::Clock), never from Topcoat.

use std::time::Duration;

use crate::{clock, model::Instant};

/// How long a Login lasts without being used.
pub const LOGIN_LIFETIME: Duration = Duration::from_hours(24 * 30);

/// How often a Login in use is pushed forward, at most.
pub const EXTEND_EVERY: Duration = Duration::from_hours(24);

/// The SHA-256 of a Login's token: what the database stores and looks up. The
/// token itself only ever lives in the browser's cookie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TokenHash([u8; 32]);

impl TokenHash {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// When a Login created or extended at `now` expires.
pub fn expires_at(now: Instant) -> Instant {
    clock::after(now, LOGIN_LIFETIME)
}

/// Whether a Login that expires at `expires_at` is no longer valid at `now`.
pub fn is_expired(expires_at: Instant, now: Instant) -> bool {
    now >= expires_at
}

/// Whether a Login last extended at `extended_at` should be extended at `now`:
/// when that was more than [`EXTEND_EVERY`] ago.
pub fn is_due_for_extension(extended_at: Instant, now: Instant) -> bool {
    now > clock::after(extended_at, EXTEND_EVERY)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;
    const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

    fn days_from_now(days: i64) -> Instant {
        Instant::from_unix_millis(NOW.unix_millis() + days * DAY)
    }

    #[test]
    fn a_login_lasts_thirty_days() {
        assert_eq!(expires_at(NOW), days_from_now(30));
    }

    #[test]
    fn a_login_expires_at_its_expiry() {
        let expiry = days_from_now(30);
        for (now, expired) in [
            (NOW, false),
            (Instant::from_unix_millis(expiry.unix_millis() - 1), false),
            (expiry, true),
            (days_from_now(31), true),
        ] {
            assert_eq!(is_expired(expiry, now), expired, "{now:?}");
        }
    }

    #[test]
    fn a_login_is_extended_once_it_is_more_than_a_day_old() {
        for (extended_at, due) in [
            (NOW, false),
            (days_from_now(-1), false),
            (Instant::from_unix_millis(NOW.unix_millis() - DAY - 1), true),
            (days_from_now(-29), true),
        ] {
            assert_eq!(
                is_due_for_extension(extended_at, NOW),
                due,
                "{extended_at:?}"
            );
        }
    }
}
