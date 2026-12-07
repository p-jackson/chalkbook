use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, now_plus};

const MINUTE_MILLIS: i64 = 60 * 1000;

async fn log_in(app: &TestApp, email: &str, password: &str, ip: Option<&str>) -> TestResponse {
    let headers: Vec<(&str, &str)> = ip.map(|ip| ("fly-client-ip", ip)).into_iter().collect();
    app.client()
        .post_form_with(
            "/login",
            &[("email", email), ("password", password)],
            &headers,
        )
        .await
}

async fn fail_times(app: &TestApp, times: usize, email: &str) {
    for _ in 0..times {
        let response = log_in(app, email, "wrong-password", None).await;
        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}

#[tokio::test]
async fn ten_failures_lock_the_email_until_fifteen_minutes_pass() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let email = &alice.user.email;
    fail_times(&app, 10, email).await;

    for (minutes, message) in [
        (0, "Too many attempts, try again in 15 minutes"),
        (5, "Too many attempts, try again in 10 minutes"),
        (14, "Too many attempts, try again in 1 minute"),
    ] {
        app.set_now(now_plus(minutes * MINUTE_MILLIS));
        for password in ["wrong-password", alice.user.password] {
            let response = log_in(&app, email, password, None).await;

            assert_eq!(response.status, StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(response.text("[role=alert]").as_deref(), Some(message));
            assert_eq!(response.value("input[name=email]").as_ref(), Some(email));
            assert_eq!(response.set_cookies, Vec::<String>::new());
        }
    }

    app.set_now(now_plus(15 * MINUTE_MILLIS));
    let response = log_in(&app, email, alice.user.password, None).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn the_email_is_counted_whatever_its_case_and_whether_or_not_it_exists() {
    let app = TestApp::new().await;
    fail_times(&app, 5, "nobody@example.test").await;
    fail_times(&app, 5, " Nobody@Example.TEST ").await;

    let response = log_in(&app, "nobody@example.test", "wrong-password", None).await;

    assert_eq!(response.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_lockout_leaves_other_users_and_existing_logins_alone() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    let client = TestClient::logged_in(&app, &alice).await;
    fail_times(&app, 10, &alice.user.email).await;

    assert_eq!(client.get("/").await.status, StatusCode::OK);
    let response = log_in(&app, &bob.user.email, bob.user.password, None).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn logging_in_starts_the_count_again() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    fail_times(&app, 9, &alice.user.email).await;

    TestClient::logged_in(&app, &alice).await;

    fail_times(&app, 10, &alice.user.email).await;
}

#[tokio::test]
async fn fifty_failures_lock_the_address_fly_reports() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let (email, password) = (&alice.user.email, alice.user.password);
    for n in 0..50 {
        let guess = format!("nobody{n}@example.test");
        let response = log_in(&app, &guess, "wrong-password", Some("203.0.113.1")).await;
        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{n}");
    }

    let same_address = log_in(&app, email, password, Some("203.0.113.1")).await;
    let other_address = log_in(&app, email, password, Some("203.0.113.2")).await;

    assert_eq!(same_address.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(other_address.status, StatusCode::SEE_OTHER);
}
