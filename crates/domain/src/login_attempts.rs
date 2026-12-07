use std::{
    collections::HashMap,
    hash::Hash,
    net::{IpAddr, Ipv6Addr},
    time::Duration,
};

use crate::{account::Email, clock, model::Instant};

/// How long a failed login counts.
pub const ATTEMPT_WINDOW: Duration = Duration::from_mins(15);

/// How many logins may fail for one email within [`ATTEMPT_WINDOW`].
pub const MAX_FAILURES_PER_EMAIL: usize = 10;

/// How many logins may fail from one [`Client`] within [`ATTEMPT_WINDOW`].
/// Looser than the limit per email, because people share addresses.
pub const MAX_FAILURES_PER_CLIENT: usize = 50;

/// Where a login comes from: an IPv4 address, or the /64 network of an IPv6
/// one, since a single device can use every address in its /64.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Client(IpAddr);

impl From<IpAddr> for Client {
    fn from(address: IpAddr) -> Self {
        Self(match address.to_canonical() {
            IpAddr::V4(address) => IpAddr::V4(address),
            IpAddr::V6(address) => {
                let network = address.to_bits() & (u128::MAX << 64);
                IpAddr::V6(Ipv6Addr::from_bits(network))
            }
        })
    }
}

/// A login was refused without checking the password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyAttempts {
    /// When the next attempt is allowed, in minutes from now, rounded up.
    pub retry_in_minutes: u64,
}

/// A login that [`LoginAttempts::begin`] allowed.
#[derive(Debug)]
#[must_use = "an attempt counts as failed until it's passed to `succeeded`"]
pub struct Attempt {
    email: Option<Email>,
    client: Option<Client>,
    at: Instant,
}

/// The recent failed logins, by email and by client.
///
/// An attempt counts as failed from the moment it begins until it succeeds, so
/// guesses sent all at once can't get past the limit while their passwords are
/// still being checked. Refused attempts don't count, so a lockout always ends.
#[derive(Debug)]
pub struct LoginAttempts {
    by_email: Failures<Email>,
    by_client: Failures<Client>,
}

impl Default for LoginAttempts {
    fn default() -> Self {
        Self {
            by_email: Failures::new(MAX_FAILURES_PER_EMAIL),
            by_client: Failures::new(MAX_FAILURES_PER_CLIENT),
        }
    }
}

impl LoginAttempts {
    /// Allows a login at `now` and counts it as failed, or refuses it. `email`
    /// is `None` when what was typed can't be anyone's, and `client` when the
    /// address isn't known.
    pub fn begin(
        &mut self,
        email: Option<Email>,
        client: Option<Client>,
        now: Instant,
    ) -> Result<Attempt, TooManyAttempts> {
        self.by_email.drop_old(now);
        self.by_client.drop_old(now);
        let email_free_at = email.as_ref().and_then(|key| self.by_email.free_at(key));
        let client_free_at = client.as_ref().and_then(|key| self.by_client.free_at(key));
        if let Some(free_at) = email_free_at.max(client_free_at) {
            return Err(TooManyAttempts {
                retry_in_minutes: minutes_until(free_at, now),
            });
        }
        if let Some(email) = &email {
            self.by_email.add(email.clone(), now);
        }
        if let Some(client) = client {
            self.by_client.add(client, now);
        }
        Ok(Attempt {
            email,
            client,
            at: now,
        })
    }

    /// Records that `attempt` had the right password. That clears its email's
    /// failures, but only its own from the client's: otherwise logging in to
    /// one account would allow more guesses at the others.
    pub fn succeeded(&mut self, attempt: Attempt) {
        if let Some(email) = attempt.email {
            self.by_email.clear(&email);
        }
        if let Some(client) = attempt.client {
            self.by_client.remove_one(&client, attempt.at);
        }
    }
}

#[derive(Debug)]
struct Failures<K> {
    max: usize,
    times: HashMap<K, Vec<Instant>>,
}

impl<K: Eq + Hash> Failures<K> {
    fn new(max: usize) -> Self {
        Self {
            max,
            times: HashMap::new(),
        }
    }

    fn drop_old(&mut self, now: Instant) {
        self.times.retain(|_, times| {
            times.retain(|at| clock::after(*at, ATTEMPT_WINDOW) > now);
            !times.is_empty()
        });
    }

    fn free_at(&self, key: &K) -> Option<Instant> {
        let times = self.times.get(key)?;
        if times.len() < self.max {
            return None;
        }
        let oldest = times.iter().min()?;
        Some(clock::after(*oldest, ATTEMPT_WINDOW))
    }

    fn add(&mut self, key: K, at: Instant) {
        self.times.entry(key).or_default().push(at);
    }

    fn clear(&mut self, key: &K) {
        self.times.remove(key);
    }

    fn remove_one(&mut self, key: &K, at: Instant) {
        if let Some(times) = self.times.get_mut(key)
            && let Some(index) = times.iter().position(|time| *time == at)
        {
            times.swap_remove(index);
        }
    }
}

fn minutes_until(then: Instant, now: Instant) -> u64 {
    let millis = then.unix_millis().saturating_sub(now.unix_millis());
    u64::try_from(millis).unwrap_or(0).div_ceil(60_000).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn at(millis: i64) -> Instant {
        Instant::from_unix_millis(1_767_603_600_000 + millis)
    }

    fn email(text: &str) -> Email {
        Email::parse(text).unwrap()
    }

    fn client(text: &str) -> Client {
        Client::from(text.parse::<IpAddr>().unwrap())
    }

    fn fail(
        attempts: &mut LoginAttempts,
        email: Option<Email>,
        client: Option<Client>,
        now: Instant,
    ) {
        drop(attempts.begin(email, client, now).unwrap());
    }

    fn retry_in(
        attempts: &mut LoginAttempts,
        email: Option<Email>,
        client: Option<Client>,
        now: Instant,
    ) -> Option<u64> {
        attempts
            .begin(email, client, now)
            .err()
            .map(|refused| refused.retry_in_minutes)
    }

    #[test]
    fn the_eleventh_attempt_for_an_email_is_refused() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..10 {
            fail(&mut attempts, Some(email("me@example.com")), None, at(0));
        }

        assert_eq!(
            retry_in(&mut attempts, Some(email("me@example.com")), None, at(0)),
            Some(15)
        );
        assert_eq!(
            retry_in(&mut attempts, Some(email("you@example.com")), None, at(0)),
            None
        );
    }

    #[test]
    fn the_wait_is_rounded_up_to_whole_minutes_and_then_ends() {
        for (now, expected) in [
            (at(1), Some(15)),
            (at(MINUTE), Some(14)),
            (at(MINUTE + 1), Some(14)),
            (at(14 * MINUTE), Some(1)),
            (at(15 * MINUTE - 1), Some(1)),
            (at(15 * MINUTE), None),
        ] {
            let mut attempts = LoginAttempts::default();
            for _ in 0..10 {
                fail(&mut attempts, Some(email("me@example.com")), None, at(0));
            }

            assert_eq!(
                retry_in(&mut attempts, Some(email("me@example.com")), None, now),
                expected,
                "{now:?}"
            );
        }
    }

    #[test]
    fn each_failure_stops_counting_fifteen_minutes_after_it_happened() {
        let mut attempts = LoginAttempts::default();
        for minute in 0..10 {
            fail(
                &mut attempts,
                Some(email("me@example.com")),
                None,
                at(minute * MINUTE),
            );
        }

        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                None,
                at(10 * MINUTE)
            ),
            Some(5)
        );
        fail(
            &mut attempts,
            Some(email("me@example.com")),
            None,
            at(15 * MINUTE),
        );
        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                None,
                at(15 * MINUTE)
            ),
            Some(1)
        );
    }

    #[test]
    fn refused_attempts_dont_extend_the_lockout() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..10 {
            fail(&mut attempts, Some(email("me@example.com")), None, at(0));
        }
        for minute in 1..15 {
            assert!(
                retry_in(
                    &mut attempts,
                    Some(email("me@example.com")),
                    None,
                    at(minute * MINUTE)
                )
                .is_some()
            );
        }

        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                None,
                at(15 * MINUTE)
            ),
            None
        );
    }

    #[test]
    fn succeeding_clears_the_emails_failures() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..9 {
            fail(&mut attempts, Some(email("me@example.com")), None, at(0));
        }
        let attempt = attempts
            .begin(Some(email("me@example.com")), None, at(0))
            .unwrap();
        attempts.succeeded(attempt);

        for _ in 0..10 {
            fail(&mut attempts, Some(email("me@example.com")), None, at(0));
        }
        assert_eq!(
            retry_in(&mut attempts, Some(email("me@example.com")), None, at(0)),
            Some(15)
        );
    }

    #[test]
    fn a_client_is_refused_after_fifty_failures_across_emails() {
        let mut attempts = LoginAttempts::default();
        for n in 0..50 {
            fail(
                &mut attempts,
                Some(email(&format!("user{n}@example.com"))),
                Some(client("203.0.113.1")),
                at(0),
            );
        }

        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                Some(client("203.0.113.1")),
                at(0)
            ),
            Some(15)
        );
        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                Some(client("203.0.113.2")),
                at(0)
            ),
            None
        );
    }

    #[test]
    fn malformed_emails_count_against_the_client() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..50 {
            fail(&mut attempts, None, Some(client("203.0.113.1")), at(0));
        }

        assert_eq!(
            retry_in(&mut attempts, None, Some(client("203.0.113.1")), at(0)),
            Some(15)
        );
        assert_eq!(retry_in(&mut attempts, None, None, at(0)), None);
    }

    #[test]
    fn succeeding_takes_back_only_its_own_attempt_from_the_client() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..49 {
            fail(&mut attempts, None, Some(client("203.0.113.1")), at(0));
        }
        for _ in 0..3 {
            let attempt = attempts
                .begin(
                    Some(email("me@example.com")),
                    Some(client("203.0.113.1")),
                    at(0),
                )
                .unwrap();
            attempts.succeeded(attempt);
        }

        fail(&mut attempts, None, Some(client("203.0.113.1")), at(0));
        assert_eq!(
            retry_in(&mut attempts, None, Some(client("203.0.113.1")), at(0)),
            Some(15)
        );
    }

    #[test]
    fn when_both_limits_are_reached_the_longer_wait_is_given() {
        let mut attempts = LoginAttempts::default();
        for _ in 0..10 {
            fail(&mut attempts, Some(email("me@example.com")), None, at(0));
        }
        for _ in 0..50 {
            fail(
                &mut attempts,
                None,
                Some(client("203.0.113.1")),
                at(5 * MINUTE),
            );
        }

        assert_eq!(
            retry_in(
                &mut attempts,
                Some(email("me@example.com")),
                Some(client("203.0.113.1")),
                at(5 * MINUTE)
            ),
            Some(15)
        );
    }

    #[test]
    fn ipv6_clients_are_their_64_bit_network() {
        assert_eq!(client("2001:db8:1:2::1"), client("2001:db8:1:2:ffff::9"));
        assert_ne!(client("2001:db8:1:2::1"), client("2001:db8:1:3::1"));
        assert_eq!(client("::ffff:203.0.113.1"), client("203.0.113.1"));
        assert_ne!(client("203.0.113.1"), client("203.0.113.2"));
    }

    #[test]
    fn old_failures_are_forgotten() {
        let mut attempts = LoginAttempts::default();
        for n in 0..5 {
            fail(
                &mut attempts,
                Some(email(&format!("user{n}@example.com"))),
                Some(client("203.0.113.1")),
                at(0),
            );
        }

        fail(
            &mut attempts,
            Some(email("me@example.com")),
            None,
            at(15 * MINUTE),
        );

        assert_eq!(attempts.by_email.times.len(), 1);
        assert!(attempts.by_client.times.is_empty());
    }
}
