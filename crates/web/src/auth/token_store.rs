//! The session cookie in `test-support` builds.
//!
//! Topcoat always names its cookie `__Host-session` and marks it `Secure`, and
//! WebKit (Playwright's on Linux too) drops `Secure` cookies on
//! `http://localhost` (WebKit bug 232088). So test builds carry the token in a
//! plain `session` cookie instead: `HttpOnly`, `SameSite=Lax`, `Path=/`, without
//! `Secure` or the prefix (Auth and sign-up, #14). Production keeps Topcoat's.

use std::time::Duration;

use topcoat::{
    context::Cx,
    cookie::{Cookie, Cookies as _, SameSite, cookies, time},
    session::{Token, TokenStore, TokenStoreFuture},
};

/// The cookie's name.
pub(crate) const COOKIE: &str = "session";

/// A [`TokenStore`] writing [`COOKIE`] without `Secure`.
pub(crate) struct PlainCookieTokenStore;

impl TokenStore for PlainCookieTokenStore {
    fn read<'a>(&'a self, cx: &'a Cx) -> TokenStoreFuture<'a, Option<Token>> {
        Box::pin(async move {
            Ok(cookies(cx)
                .get(COOKIE)
                .and_then(|cookie| Token::decode(cookie.value_trimmed()).ok()))
        })
    }

    fn write<'a>(
        &'a self,
        cx: &'a Cx,
        token: Token,
        max_age: Duration,
    ) -> TokenStoreFuture<'a, ()> {
        Box::pin(async move {
            let max_age = time::Duration::try_from(max_age)?;
            cookies(cx).add(
                Cookie::build((COOKIE, token.encode()))
                    .http_only(true)
                    .same_site(SameSite::Lax)
                    .path("/")
                    .max_age(max_age),
            );
            Ok(())
        })
    }

    fn delete<'a>(&'a self, cx: &'a Cx) -> TokenStoreFuture<'a, ()> {
        Box::pin(async move {
            cookies(cx).remove(Cookie::build((COOKIE, "")).path("/"));
            Ok(())
        })
    }
}
