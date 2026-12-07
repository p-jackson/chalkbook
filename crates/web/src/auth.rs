mod login_limiter;
mod password;
#[cfg(feature = "test-support")]
pub(crate) mod token_store;

use domain::{
    account::{self, Email, PASSWORD_MAX_CHARS, PASSWORD_MIN_CHARS, PasswordError},
    clock::Clock,
    login::{self, TokenHash},
    login_attempts::TooManyAttempts,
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

pub(crate) use login_limiter::LoginLimiter;
pub(crate) use password::hash as hash_password;

use crate::pool;

#[derive(Debug)]
pub(crate) enum AuthError {
    LoggedOut { redirect_to_login: Option<String> },
    Failed(topcoat::Error),
}

impl From<AuthError> for topcoat::Error {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::LoggedOut {
                redirect_to_login: Some(url),
            } => see_other(url).into(),
            AuthError::LoggedOut {
                redirect_to_login: None,
            } => unauthorized().into(),
            AuthError::Failed(error) => error,
        }
    }
}

pub(crate) async fn require_user(cx: &Cx) -> Result<UserId, AuthError> {
    match current_user(cx).await {
        Ok(Some(user)) => Ok(*user),
        Ok(None) => Err(AuthError::LoggedOut {
            redirect_to_login: login_redirect(cx),
        }),
        Err(error) => Err(AuthError::Failed(error.clone())),
    }
}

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
        session::refresh(cx).await?;
    }
    Ok(())
}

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

pub(crate) fn local_path(next: &str) -> Option<&str> {
    let mut chars = next.chars();
    let local = chars.next() == Some('/')
        && !matches!(chars.next(), Some('/'))
        && !next
            .chars()
            .any(|ch| ch == '\\' || ch.is_whitespace() || ch.is_control());
    local.then_some(next)
}

pub(crate) enum LoginOutcome {
    LoggedIn,
    Incorrect,
    Refused(TooManyAttempts),
}

pub(crate) async fn attempt_login(
    cx: &Cx,
    email: &str,
    password: &str,
) -> topcoat::Result<LoginOutcome> {
    let limiter = context::<LoginLimiter>(cx);
    let email = Email::parse(email).ok();
    let attempt = match limiter.begin(cx, email.clone()) {
        Ok(attempt) => attempt,
        Err(refused) => return Ok(LoginOutcome::Refused(refused)),
    };
    let Some(user) = check_credentials(cx, email.as_ref(), password).await? else {
        return Ok(LoginOutcome::Incorrect);
    };
    limiter.succeeded(attempt);
    log_in(cx, user).await?;
    Ok(LoginOutcome::LoggedIn)
}

fn longer_than_any_accounts_password(password: &str) -> bool {
    password.chars().count() > PASSWORD_MAX_CHARS
}

async fn check_credentials(
    cx: &Cx,
    email: Option<&Email>,
    password: &str,
) -> topcoat::Result<Option<UserId>> {
    if longer_than_any_accounts_password(password) {
        return Ok(None);
    }
    let credentials = match email {
        Some(email) => db::users::credentials(pool(cx), email).await?,
        None => None,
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

pub(crate) async fn log_in(cx: &Cx, user: UserId) -> topcoat::Result<()> {
    let now = clock(cx).now();
    let started = session::start(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    db::logins::delete_expired(&mut tx, user, now).await?;
    db::logins::create(&mut tx, user, &TokenHash::new(*started.token_hash), now).await?;
    tx.commit().await?;
    Ok(())
}

pub(crate) async fn is_current_password(
    cx: &Cx,
    user: UserId,
    password: String,
) -> topcoat::Result<bool> {
    if longer_than_any_accounts_password(&password) {
        return Ok(false);
    }
    match db::users::password_hash(pool(cx), user).await? {
        Some(hash) => password::verify(password, hash).await,
        None => Ok(false),
    }
}

pub(crate) fn new_password_error(password: &str) -> Option<String> {
    account::check_new_password(password)
        .err()
        .map(|error| match error {
            PasswordError::TooShort => {
                format!("Password must be at least {PASSWORD_MIN_CHARS} characters")
            }
            PasswordError::TooLong => {
                format!("Password must be at most {PASSWORD_MAX_CHARS} characters")
            }
        })
}

pub(crate) async fn change_password(
    cx: &Cx,
    user: UserId,
    new_password: String,
) -> topcoat::Result<()> {
    let password_hash = hash_password(new_password).await?;
    let now = clock(cx).now();
    let mut tx = db::write_tx(pool(cx)).await?;
    db::users::set_password(&mut tx, user, &password_hash).await?;
    db::logins::delete_all(&mut tx, user).await?;
    let rotated = session::start(cx).await?;
    db::logins::create(&mut tx, user, &TokenHash::new(*rotated.token_hash), now).await?;
    tx.commit().await?;
    Ok(())
}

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

pub(crate) fn clock(cx: &Cx) -> &Clock {
    context(cx)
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
