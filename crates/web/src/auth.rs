//! Who's logged in (Auth and sign-up, #14).
//!
//! Topcoat's `session::` API issues the token and carries it in a cookie; we
//! keep a Login row per token in `db::logins`, with times from our [`Clock`].
//! Topcoat's own `expires_at` is ignored. [`require_user`] is the guard: the
//! logged-in layout calls it for every page under it, pages call it for the
//! user's id, and every shard and procedure calls it first (ADR 0004).

mod password;
#[cfg(feature = "test-support")]
pub(crate) mod token_store;

use domain::{
    account::{Email, PASSWORD_MAX_CHARS},
    clock::Clock,
    login::{self, TokenHash},
    model::{Instant, UserId},
};
use serde::Serialize;
use topcoat::{
    context::{Cx, context, memoize},
    router::{
        Method,
        error::{see_other, unauthorized},
        href,
        request::{method, uri},
    },
    session,
};

pub(crate) use password::hash as hash_password;

use crate::pool;

/// Why [`require_user`] let nobody through.
#[derive(Debug)]
pub(crate) enum AuthError {
    /// No Login, or an expired one. A page is sent to log in, with `next` set
    /// to come back; a shard or procedure gets a 401.
    LoggedOut { login: Option<String> },
    /// The Login couldn't be checked.
    Failed(topcoat::Error),
}

impl From<AuthError> for topcoat::Error {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::LoggedOut { login: Some(url) } => see_other(url).into(),
            AuthError::LoggedOut { login: None } => unauthorized().into(),
            AuthError::Failed(error) => error,
        }
    }
}

/// The logged-in user, or an [`AuthError`]. Checked once per request: later
/// calls share the first one's answer.
pub(crate) async fn require_user(cx: &Cx) -> Result<UserId, AuthError> {
    match current_user(cx).await {
        Ok(Some(user)) => Ok(*user),
        Ok(None) => Err(AuthError::LoggedOut {
            login: login_redirect(cx),
        }),
        Err(error) => Err(AuthError::Failed(error.clone())),
    }
}

/// The user whose unexpired Login the request carries, if any. Extends that
/// Login when it's [due](login::is_due_for_extension).
#[memoize]
async fn current_user(cx: &Cx) -> Result<Option<UserId>, topcoat::Error> {
    let Some(token) = session::token_hash(cx).await? else {
        return Ok(None);
    };
    let token = TokenHash::new(*token);
    let now = clock(cx).now();
    let Some(found) = db::logins::find(pool(cx), &token, now).await? else {
        return Ok(None);
    };
    if login::is_due_for_extension(found.extended_at, now) {
        extend_login(cx, found.user, &token, now).await?;
    }
    Ok(Some(found.user))
}

/// Pushes the request's Login forward by [`login::LOGIN_LIFETIME`], in the
/// database and in the cookie. The one write a GET may make, exempted from the
/// `no-writes-on-get` boundary rule: it only ever touches the requester's own
/// Login, so a forged request gains nothing by triggering it.
async fn extend_login(
    cx: &Cx,
    user: UserId,
    token: &TokenHash,
    now: Instant,
) -> topcoat::Result<()> {
    let mut tx = db::write_tx(pool(cx)).await?;
    let extended = db::logins::extend(&mut tx, user, token, now).await?;
    tx.commit().await?;
    if extended {
        // Re-issues the cookie for another full lifetime; its own `expires_at`
        // comes from the system clock, so it's ignored.
        session::refresh(cx).await?;
    }
    Ok(())
}

/// Where a logged-out request goes: for a page, the login page with `next`
/// pointing back at it; for a shard or procedure, nowhere (it gets a 401,
/// which sends Topcoat's runtime to the page, which redirects).
fn login_redirect(cx: &Cx) -> Option<String> {
    #[derive(Serialize)]
    struct Next<'a> {
        next: &'a str,
    }

    let uri = uri(cx);
    let path = uri.path();
    if path.starts_with("/rpc/") || path.starts_with("/shards/") {
        return None;
    }
    let login = href!(crate::app::login::login_page);
    if matches!(method(cx), &Method::GET | &Method::HEAD) {
        let here = uri.path_and_query().map_or(path, |here| here.as_str());
        Some(login.query(Next { next: here }).resolve(cx))
    } else {
        Some(login.resolve(cx))
    }
}

/// `next` if it's a path on this site to send someone to after logging in, so
/// a link can't bounce them to another site. It must start with one `/`, and
/// contain no `\`, whitespace or control characters, which browsers skip or
/// read as `/`.
pub(crate) fn local_path(next: &str) -> Option<&str> {
    let mut chars = next.chars();
    let local = chars.next() == Some('/')
        && !matches!(chars.next(), Some('/'))
        && !next
            .chars()
            .any(|ch| ch == '\\' || ch.is_whitespace() || ch.is_control());
    local.then_some(next)
}

/// The user these credentials belong to, if the password is right. Every
/// failure looks the same and takes as long: an unknown email is checked
/// against a hash nobody has.
pub(crate) async fn check_credentials(
    cx: &Cx,
    email: &str,
    password: &str,
) -> topcoat::Result<Option<UserId>> {
    if password.chars().count() > PASSWORD_MAX_CHARS {
        // No account has a password this long, and hashing it is wasted work.
        return Ok(None);
    }
    let credentials = match Email::parse(email) {
        Ok(email) => db::users::credentials(pool(cx), &email).await?,
        Err(_) => None,
    };
    let password = password.to_owned();
    if let Some(credentials) = credentials {
        let matches = password::verify(password, credentials.password_hash).await?;
        Ok(matches.then_some(credentials.user))
    } else {
        password::verify_nobody(password).await?;
        Ok(None)
    }
}

/// Logs `user` in: deletes their expired Logins, then starts a fresh one,
/// issuing its token to the browser.
pub(crate) async fn log_in(cx: &Cx, user: UserId) -> topcoat::Result<()> {
    let now = clock(cx).now();
    let started = session::start(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    db::logins::delete_expired(&mut tx, user, now).await?;
    db::logins::create(&mut tx, user, &TokenHash::new(*started.token_hash), now).await?;
    tx.commit().await?;
    Ok(())
}

/// Logs the request's browser out: tells it to drop its token and deletes the
/// Login. Fine to call when nobody's logged in.
pub(crate) async fn log_out(cx: &Cx) -> topcoat::Result<()> {
    let user = current_user(cx).await.as_ref().ok().copied().flatten();
    let Some(token) = session::stop(cx).await? else {
        return Ok(());
    };
    if let Some(user) = user {
        let mut tx = db::write_tx(pool(cx)).await?;
        db::logins::delete(&mut tx, user, &TokenHash::new(*token)).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// The clock every request reads "now" from.
pub(crate) fn clock(cx: &Cx) -> Clock {
    *context::<Clock>(cx)
}

#[cfg(test)]
mod tests {
    use super::local_path;

    #[test]
    fn local_paths_are_allowed() {
        for next in ["/", "/sessions", "/sessions/3?tab=sets", "/a/b#c"] {
            assert_eq!(local_path(next), Some(next), "{next}");
        }
    }

    #[test]
    fn anything_that_could_leave_the_site_is_refused() {
        for next in [
            "",
            "sessions",
            "https://evil.example",
            "//evil.example",
            "/\\evil.example",
            "\\/evil.example",
            "/\t/evil.example",
            "/\n/evil.example",
            " /sessions",
            "/sessions page",
            "javascript:alert(1)",
        ] {
            assert_eq!(local_path(next), None, "{next:?}");
        }
    }
}
