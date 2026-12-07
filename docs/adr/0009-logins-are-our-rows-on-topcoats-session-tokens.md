# Logins are our rows on Topcoat's session tokens

Topcoat's `session` API issues the login token and carries it in a cookie. Chalkbook keeps one **Login** row per token in `db::logins`, and takes its times from our `Clock`, so frozen-clock tests control expiry. Topcoat's own `expires_at` comes from the system clock and is ignored. `SessionLifetime` only sets the cookie's Max-Age.

`require_user` is the one guard. The logged-in layout calls it for every page under it, pages call it for the user's id, and every shard and procedure calls it first (ADR 0004). A logged-out page request is redirected to `/login?next=…`. A logged-out shard or procedure gets a 401, which sends Topcoat's runtime to the page, and the page redirects.

A Login is extended at most once a day. That's the one write a GET may make, and the `no-writes-on-get` rule exempts it: it only touches the requester's own Login, so a forged request gains nothing.

The router's layers run most recently added first, so `RuntimeLayer` turns a page rerun into a GET before `CookieLayer` and the app see it.

Passwords are Argon2id at OWASP's first recommendation (19 MiB, 2 iterations, 1 lane). They're hashed in `spawn_blocking`, before any write transaction opens, so the write lock isn't held while hashing. A password longer than `PASSWORD_MAX_CHARS` is refused without hashing. An unknown email is verified against a hash nobody has, so every failed login looks the same and takes as long.

Changing the password deletes every Login the user has and starts a new one for the browser that changed it, in one transaction. The old cookie stops working even in that browser.

Failed logins are limited in memory, since there's only one Machine (ADR 0007): 10 in 15 minutes for an email, and 50 for a client, which is the address in `Fly-Client-IP` or its /64 for IPv6. Past the limit, a login is refused without checking the password, even if it's the right one. An attempt counts as failed until it succeeds, so guesses sent at the same time can't slip past the limit. Restarting the server clears the limits. Without the header, as in development, only the limit per email applies.

## Considered Options

- **Topcoat's session expiry:** rejected. It reads the system clock, which tests can't freeze.
- **Topcoat's `__Host-session` cookie in tests too:** rejected. It's `Secure`, and WebKit (Playwright's, on Linux too) drops `Secure` cookies on `http://localhost` (WebKit bug 232088). `test-support` builds use a plain `session` cookie (`HttpOnly`, `SameSite=Lax`, `Path=/`) instead. Production keeps Topcoat's.
- **Production Argon2 parameters in tests:** rejected. Tests sign up hundreds of times. `test-support` builds hash with Argon2's cheapest parameters, and the PHC string carries them, so verifying works either way.
- **Restarting the server to test that a lockout clears:** rejected. The limits are in memory, so a restart clears them anyway. `test-support` builds started with `--frozen-clock` can move the clock with `POST /_clock` instead.
