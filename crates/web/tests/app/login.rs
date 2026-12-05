//! `/login`, the page guard, and how long a Login lasts.

use topcoat::router::StatusCode;

use crate::support::{DAY_MILLIS, HOUR_MILLIS, TestApp, TestClient, now_plus, select};

const INCORRECT: &str = "Email or password is incorrect";

#[tokio::test]
async fn a_logged_out_page_request_is_sent_to_log_in_and_back() {
    let app = TestApp::new().await;

    for (path, location) in [
        ("/", "/login?next=%2F"),
        ("/?tab=sets", "/login?next=%2F%3Ftab%3Dsets"),
    ] {
        let response = app.get(path).await;

        assert_eq!(response.status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(response.location.as_deref(), Some(location), "{path}");
    }
}

#[tokio::test]
async fn the_login_page_has_the_form_and_the_reset_note() {
    let app = TestApp::new().await;

    let response = app.get("/login").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.text("main h1").unwrap(), "Log in");
    let html = response.html();
    for field in [
        r#"form[method=post][action="/login"] input[name=email][type=email]"#,
        r"form input[name=password][type=password]",
        r"form button[type=submit]",
    ] {
        assert!(html.select(&select(field)).next().is_some(), "{field}");
    }
    assert!(response.body.contains("Contact the admin to reset it"));
    assert!(html.select(&select("input[name=next]")).next().is_none());
}

#[tokio::test]
async fn the_login_page_keeps_a_local_next_and_drops_any_other() {
    let app = TestApp::new().await;

    let local = app.get("/login?next=%2F%3Ftab%3Dsets").await;
    let elsewhere = app.get("/login?next=%2F%2Fevil.example").await;

    assert_eq!(
        local.value("input[name=next]").as_deref(),
        Some("/?tab=sets")
    );
    assert_eq!(elsewhere.value("input[name=next]"), None);
}

#[tokio::test]
async fn logging_in_lands_on_home() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = app.client();

    let response = client
        .post_form(
            "/login",
            &[
                ("email", "alice@example.test"),
                ("password", "fixture-password"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/"));
    let home = client.get("/").await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(home.body.contains(&alice.user.email));
}

#[tokio::test]
async fn the_email_is_matched_whatever_its_case_and_spacing() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", "  Alice@Example.TEST "),
                ("password", "fixture-password"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn logging_in_returns_to_a_local_next() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", "alice@example.test"),
                ("password", "fixture-password"),
                ("next", "/?tab=sets"),
            ],
        )
        .await;

    assert_eq!(response.location.as_deref(), Some("/?tab=sets"));
}

#[tokio::test]
async fn a_non_local_next_is_ignored() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    for next in ["//evil.example", "https://evil.example/", "/\\evil.example"] {
        let response = app
            .client()
            .post_form(
                "/login",
                &[
                    ("email", "alice@example.test"),
                    ("password", "fixture-password"),
                    ("next", next),
                ],
            )
            .await;

        assert_eq!(response.location.as_deref(), Some("/"), "{next}");
    }
}

#[tokio::test]
async fn every_failure_gets_the_same_message() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    for (email, password) in [
        ("alice@example.test", "wrong-password"),
        ("alice@example.test", ""),
        ("nobody@example.test", "fixture-password"),
        ("not an email", "fixture-password"),
        ("", ""),
        ("alice@example.test", &"x".repeat(129)),
    ] {
        let client = app.client();
        let response = client
            .post_form("/login", &[("email", email), ("password", password)])
            .await;

        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{email} {password}"
        );
        assert_eq!(response.text("[role=alert]").as_deref(), Some(INCORRECT));
        assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
    }
}

#[tokio::test]
async fn a_failed_login_keeps_the_email_and_next_but_not_the_password() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", " alice@example.test "),
                ("password", "wrong-password"),
                ("next", "/?tab=sets"),
            ],
        )
        .await;

    assert_eq!(
        response.value("input[name=email]").as_deref(),
        Some("alice@example.test")
    );
    assert_eq!(response.value("input[name=password]"), None);
    assert_eq!(
        response.value("input[name=next]").as_deref(),
        Some("/?tab=sets")
    );
}

#[tokio::test]
async fn a_cross_site_login_post_is_refused() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form_with(
            "/login",
            &[
                ("email", "alice@example.test"),
                ("password", "fixture-password"),
            ],
            &[
                ("origin", "https://evil.example"),
                ("sec-fetch-site", "cross-site"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_login_older_than_thirty_days_is_rejected() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    app.set_now(now_plus(30 * DAY_MILLIS));
    let response = client.get("/").await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/login?next=%2F"));
}

#[tokio::test]
async fn a_login_unused_for_just_under_thirty_days_still_works() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    app.set_now(now_plus(30 * DAY_MILLIS - 1));

    assert_eq!(client.get("/").await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_login_used_daily_keeps_working() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for day in 1..=90 {
        app.set_now(now_plus(day * DAY_MILLIS + HOUR_MILLIS));
        let response = client.get("/").await;

        assert_eq!(response.status, StatusCode::OK, "day {day}");
    }
}

#[tokio::test]
async fn a_login_is_extended_at_most_once_a_day() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    app.set_now(now_plus(23 * HOUR_MILLIS));
    let same_day = client.get("/").await;
    app.set_now(now_plus(25 * HOUR_MILLIS));
    let next_day = client.get("/").await;
    let again = client.get("/").await;

    assert!(
        same_day.set_cookies.is_empty(),
        "{:?}",
        same_day.set_cookies
    );
    assert_eq!(next_day.set_cookies.len(), 1, "the cookie is re-issued");
    assert!(again.set_cookies.is_empty(), "{:?}", again.set_cookies);
    // Extended at hour 25, not 23, so it lasts 30 days from hour 25.
    app.set_now(now_plus(30 * DAY_MILLIS + 25 * HOUR_MILLIS));
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn logging_in_deletes_that_users_expired_logins() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    TestClient::logged_in(&app, &alice).await;
    TestClient::logged_in(&app, &bob).await;

    app.set_now(now_plus(31 * DAY_MILLIS));
    TestClient::logged_in(&app, &alice).await;

    assert_eq!(login_rows(&app, alice.user.id).await, 1);
    assert_eq!(
        login_rows(&app, bob.user.id).await,
        1,
        "bob's expired Login stays"
    );
}

async fn login_rows(app: &TestApp, user: i64) -> i64 {
    #[expect(
        clippy::disallowed_methods,
        reason = "counting rows across expiry is a test-only question"
    )]
    let count: (i64,) = sqlx::query_as("SELECT count(*) FROM logins WHERE user_id = ?")
        .bind(user)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    count.0
}

/// The cookie Topcoat issues in production builds (Auth and sign-up, #14).
#[cfg(not(feature = "test-support"))]
#[tokio::test]
async fn production_sets_a_host_prefixed_secure_cookie() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", "alice@example.test"),
                ("password", "fixture-password"),
            ],
        )
        .await;

    let [cookie] = response.set_cookies.as_slice() else {
        panic!("{:?}", response.set_cookies);
    };
    assert!(cookie.starts_with("__Host-session="), "{cookie}");
    for attribute in [
        "Secure",
        "HttpOnly",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=2592000",
    ] {
        assert!(
            cookie.split("; ").any(|part| part == attribute),
            "{attribute} in {cookie}"
        );
    }
}

/// The plain cookie test builds use, since WebKit drops `Secure` cookies on
/// `http://localhost`.
#[cfg(feature = "test-support")]
#[tokio::test]
async fn test_builds_set_a_plain_session_cookie() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", "alice@example.test"),
                ("password", "fixture-password"),
            ],
        )
        .await;

    let [cookie] = response.set_cookies.as_slice() else {
        panic!("{:?}", response.set_cookies);
    };
    assert!(cookie.starts_with("session="), "{cookie}");
    let parts: Vec<&str> = cookie.split("; ").collect();
    for attribute in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=2592000"] {
        assert!(parts.contains(&attribute), "{attribute} in {cookie}");
    }
    assert!(!parts.contains(&"Secure"), "{cookie}");
}
