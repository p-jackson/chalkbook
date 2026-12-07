use std::process::{Command, Output};

use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient};

fn chalkbook(app: &TestApp, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_chalkbook"))
        .args(args)
        .env("DATABASE_PATH", app.database_path())
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

async fn log_in_status(app: &TestApp, email: &str, password: &str) -> StatusCode {
    app.client()
        .post_form("/login", &[("email", email), ("password", password)])
        .await
        .status
}

#[tokio::test]
async fn delete_removes_that_user_only() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    let alices = TestClient::logged_in(&app, &alice).await;
    let bobs = TestClient::logged_in(&app, &bob).await;

    let output = chalkbook(&app, &["user", "delete", &alice.user.email]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(alices.get("/").await.status, StatusCode::SEE_OTHER);
    assert_eq!(
        log_in_status(&app, &alice.user.email, alice.user.password).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(bobs.get("/").await.status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_users_are_an_error() {
    let app = TestApp::new().await;

    for (email, expected) in [
        (
            "nobody@example.test",
            "there's no user with the email nobody@example.test",
        ),
        ("nobody", "`nobody` isn't an email address"),
    ] {
        let output = chalkbook(&app, &["user", "delete", email]);

        assert!(!output.status.success(), "{email}");
        let error = stderr(&output);
        assert!(error.contains(expected), "{email}: {error}");
    }
}
