//! Named seed states shared by `#[sqlx::test]`, Playwright and agents.
//!
//! Empty until the first slice that needs a fixture. Fixtures write only through
//! `db::` functions (never raw SQL), take a user name rather than hard-coding one,
//! and date everything relative to a fixed fixture "now".

// The dependency edges from the crate conventions (#12). Nothing uses them yet.
use db as _;
use domain as _;
