//! The account tables: `db::users`, `db::invites` and `db::logins`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

mod invites;
mod logins;
mod support;
mod users;
