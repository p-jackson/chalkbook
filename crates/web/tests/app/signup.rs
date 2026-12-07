use domain::invite::InviteCode;
use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, field_error, select};

const INVITE_INVALID: &str = "That invite code isn't valid";
const EMAIL_TAKEN: &str = "That email is already registered";

async fn sign_up(
    app: &TestApp,
    invite: &str,
    email: &str,
    password: &str,
) -> crate::support::TestResponse {
    app.client()
        .post_form(
            "/signup",
            &[("invite", invite), ("email", email), ("password", password)],
        )
        .await
}

#[tokio::test]
async fn the_signup_page_has_the_form() {
    let app = TestApp::new().await;

    let response = app.get("/signup").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.text("main h1").unwrap(), "Sign up");
    let html = response.html();
    for field in [
        r#"form[method=post][action="/signup"] input[name=invite]"#,
        r"form input[name=email][type=email]",
        r"form input[name=password][type=password]",
        r"form button[type=submit]",
    ] {
        assert!(html.select(&select(field)).next().is_some(), "{field}");
    }
}

#[tokio::test]
async fn the_invite_link_fills_in_the_code() {
    let app = TestApp::new().await;
    let code = InviteCode::from_bytes([1, 2, 3, 4, 5]);

    let response = app.get(&web::cli::signup_link(&code)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.value("input[name=invite]").as_deref(),
        Some(code.as_str())
    );
}

#[tokio::test]
async fn signing_up_logs_the_new_user_in() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let client = app.client();

    let response = client
        .post_form(
            "/signup",
            &[
                ("invite", &fixture.invites["unused"].to_lowercase()),
                ("email", " New+Gym@Example.TEST "),
                ("password", "a long password"),
            ],
        )
        .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    assert_eq!(response.location.as_deref(), Some("/"));
    assert_eq!(client.get("/").await.status, StatusCode::OK);
    let account = client.get("/account").await;
    assert!(account.body.contains("new+gym@example.test"));
    let from_another_browser = app
        .client()
        .post_form(
            "/login",
            &[
                ("email", "new+gym@example.test"),
                ("password", "a long password"),
            ],
        )
        .await;
    assert_eq!(from_another_browser.status, StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn a_new_user_starts_with_the_starter_exercises() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let client = app.client();

    client
        .post_form(
            "/signup",
            &[
                ("invite", &fixture.invites["unused"]),
                ("email", "new@example.test"),
                ("password", "a long password"),
            ],
        )
        .await;

    let progress = client.get("/progress").await;
    let html = progress.html();
    let mut shown: Vec<String> = html
        .select(&select("main section li a"))
        .map(|link| link.text().collect::<String>().trim().to_owned())
        .filter(|label| label != "New Exercise")
        .collect();
    shown.sort();
    let mut starters: Vec<String> = domain::exercise::starters()
        .map(|(name, _)| name.as_str().to_owned())
        .collect();
    starters.sort();
    assert_eq!(shown, starters);
}

#[tokio::test]
async fn an_invite_can_only_be_used_once() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let code = &fixture.invites["unused"];
    sign_up(&app, code, "first@example.test", "a long password").await;

    let response = sign_up(&app, code, "second@example.test", "a long password").await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        field_error(&response, "invite").as_deref(),
        Some(INVITE_INVALID)
    );
}

#[tokio::test]
async fn wrong_used_expired_and_garbled_invites_are_not_valid() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;

    for invite in [
        "ZZZZZZZZ",
        &fixture.invites["used"],
        &fixture.invites["expired"],
        "nope",
        "",
    ] {
        let response = sign_up(&app, invite, "new@example.test", "a long password").await;

        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{invite}"
        );
        assert_eq!(
            field_error(&response, "invite").as_deref(),
            Some(INVITE_INVALID),
            "{invite}"
        );
        assert_eq!(field_error(&response, "email"), None, "{invite}");
    }
}

#[tokio::test]
async fn a_taken_email_is_refused_and_the_invite_kept() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let code = &fixture.invites["unused"];

    let taken = sign_up(&app, code, "ALICE@example.test", "a long password").await;
    let other = sign_up(&app, code, "bob@example.test", "a long password").await;

    assert_eq!(taken.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(field_error(&taken, "email").as_deref(), Some(EMAIL_TAKEN));
    assert_eq!(field_error(&taken, "invite"), None);
    assert_eq!(
        other.status,
        StatusCode::SEE_OTHER,
        "the invite was used up"
    );
}

#[tokio::test]
async fn a_taken_email_isnt_revealed_without_a_valid_invite() {
    let app = TestApp::new().await;
    app.load("user", "alice").await;

    let response = sign_up(&app, "ZZZZZZZZ", "alice@example.test", "a long password").await;

    assert_eq!(
        field_error(&response, "invite").as_deref(),
        Some(INVITE_INVALID)
    );
    assert_eq!(field_error(&response, "email"), None);
}

#[tokio::test]
async fn passwords_must_be_8_to_128_characters() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let code = &fixture.invites["unused"];

    for (password, error) in [
        ("1234567", "Password must be at least 8 characters"),
        (&"x".repeat(129), "Password must be at most 128 characters"),
    ] {
        let response = sign_up(&app, code, "new@example.test", password).await;

        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(field_error(&response, "password").as_deref(), Some(error));
    }
}

#[tokio::test]
async fn malformed_emails_are_refused() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;

    let response = sign_up(
        &app,
        &fixture.invites["unused"],
        "new@example",
        "a long password",
    )
    .await;

    assert_eq!(
        field_error(&response, "email").as_deref(),
        Some("Enter an email address like name@example.com")
    );
}

#[tokio::test]
async fn a_refused_signup_keeps_the_code_and_email_but_not_the_password() {
    let app = TestApp::new().await;

    let response = sign_up(&app, " ABCD-2345 ", " New@Example.test ", "short").await;

    assert_eq!(
        response.value("input[name=invite]").as_deref(),
        Some("ABCD-2345")
    );
    assert_eq!(
        response.value("input[name=email]").as_deref(),
        Some("New@Example.test")
    );
    assert_eq!(response.value("input[name=password]"), None);
}

#[tokio::test]
async fn every_error_shows_at_once() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;

    for invite in ["nope", "ZZZZZZZZ", &fixture.invites["used"]] {
        let response = sign_up(&app, invite, "nope", "short").await;

        assert_eq!(
            field_error(&response, "invite").as_deref(),
            Some(INVITE_INVALID),
            "{invite}"
        );
        assert!(field_error(&response, "email").is_some(), "{invite}");
        assert!(field_error(&response, "password").is_some(), "{invite}");
    }
}

#[tokio::test]
async fn a_valid_invite_shows_no_error_beside_other_errors() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;

    let response = sign_up(&app, &fixture.invites["unused"], "nope", "short").await;

    assert_eq!(field_error(&response, "invite"), None);
}

#[tokio::test]
async fn signing_up_while_logged_in_replaces_this_browsers_login_with_the_new_users() {
    let app = TestApp::new().await;
    let fixture = app.load("invites", "alice").await;
    let client = TestClient::logged_in(&app, &fixture).await;

    client
        .post_form(
            "/signup",
            &[
                ("invite", &fixture.invites["unused"]),
                ("email", "bob@example.test"),
                ("password", "a long password"),
            ],
        )
        .await;

    assert!(
        client
            .get("/account")
            .await
            .body
            .contains("bob@example.test")
    );
}
