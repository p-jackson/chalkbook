use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, select};

const NEW_PASSWORD: &str = "a brand new password";

async fn change_password(client: &TestClient<'_>, current: &str, new: &str) -> TestResponse {
    client
        .post_form(
            "/account",
            &[("current_password", current), ("new_password", new)],
        )
        .await
}

async fn log_in_status(app: &TestApp, email: &str, password: &str) -> StatusCode {
    app.client()
        .post_form("/login", &[("email", email), ("password", password)])
        .await
        .status
}

fn field_error(response: &TestResponse, name: &str) -> Option<String> {
    let html = response.html();
    let input = html
        .select(&select(&format!("input[name={name}][aria-invalid=true]")))
        .next()?;
    let error_id = input.attr("aria-describedby")?.split(' ').next_back()?;
    response.text(&format!("[id='{error_id}']"))
}

#[tokio::test]
async fn changing_the_password_replaces_the_old_one() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = change_password(&client, alice.user.password, NEW_PASSWORD).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let location = response.location.unwrap();
    assert_eq!(location, "/account?password_changed=true");
    let page = client.get(&location).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(
        page.text("main [role=status]").as_deref(),
        Some("Password changed. Any other browsers have been logged out.")
    );
    assert_eq!(
        client.get("/account").await.text("main [role=status]"),
        None
    );
    let email = &alice.user.email;
    assert_eq!(
        log_in_status(&app, email, alice.user.password).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        log_in_status(&app, email, NEW_PASSWORD).await,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test]
async fn changing_the_password_rotates_this_login_and_ends_that_users_others() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    let phone = TestClient::logged_in(&app, &alice).await;
    let laptop = TestClient::logged_in(&app, &alice).await;
    let bobs = TestClient::logged_in(&app, &bob).await;
    let stolen = phone.copy();

    change_password(&phone, alice.user.password, NEW_PASSWORD).await;

    assert_eq!(phone.get("/").await.status, StatusCode::OK);
    assert_eq!(laptop.get("/").await.status, StatusCode::SEE_OTHER);
    assert_eq!(
        stolen.get("/").await.status,
        StatusCode::SEE_OTHER,
        "the cookie from before the change still works"
    );
    assert_eq!(bobs.get("/").await.status, StatusCode::OK);
    assert_eq!(
        log_in_status(&app, &bob.user.email, bob.user.password).await,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test]
async fn a_refused_change_says_why_and_changes_nothing() {
    let incorrect = Some("Current password is incorrect");
    let too_short = Some("Password must be at least 8 characters");
    let too_long = Some("Password must be at most 128 characters");
    let overlong = "x".repeat(129);
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let laptop = TestClient::logged_in(&app, &alice).await;
    let right = alice.user.password;

    for (current, new, current_error, new_error) in [
        ("wrong-password", NEW_PASSWORD, incorrect, None),
        ("", NEW_PASSWORD, incorrect, None),
        (&overlong, NEW_PASSWORD, incorrect, None),
        (right, "1234567", None, too_short),
        (right, &overlong, None, too_long),
        ("wrong-password", "", incorrect, too_short),
    ] {
        let response = change_password(&client, current, new).await;

        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{current} {new}"
        );
        assert_eq!(
            field_error(&response, "current_password").as_deref(),
            current_error,
            "{current} {new}"
        );
        assert_eq!(
            field_error(&response, "new_password").as_deref(),
            new_error,
            "{current} {new}"
        );
        assert_eq!(response.value("input[name=current_password]"), None);
        assert_eq!(response.value("input[name=new_password]"), None);
    }
    assert_eq!(client.get("/").await.status, StatusCode::OK);
    assert_eq!(laptop.get("/").await.status, StatusCode::OK);
    assert_eq!(
        log_in_status(&app, &alice.user.email, right).await,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test]
async fn changing_the_password_needs_a_login() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;

    let response = change_password(&app.client(), alice.user.password, NEW_PASSWORD).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/login"));
    assert_eq!(
        log_in_status(&app, &alice.user.email, alice.user.password).await,
        StatusCode::SEE_OTHER
    );
}
