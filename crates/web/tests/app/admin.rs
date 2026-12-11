use std::{
    io::Write as _,
    process::{Command, Output, Stdio},
};

use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient};

pub(crate) fn chalkbook(app: &TestApp, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_chalkbook"))
        .args(args)
        .env("DATABASE_PATH", app.database_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    let closed_early_by_a_command_that_reads_nothing = pipe.write_all(stdin.as_bytes()).is_err();
    drop(pipe);
    let output = child.wait_with_output().unwrap();
    assert!(!(closed_early_by_a_command_that_reads_nothing && output.status.success()));
    output
}

pub(crate) fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

async fn log_in_status(app: &TestApp, email: &str, password: &str) -> StatusCode {
    app.client()
        .post_form("/login", &[("email", email), ("password", password)])
        .await
        .status
}

#[tokio::test]
async fn set_password_changes_it_and_logs_that_user_out_everywhere() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    let alices = TestClient::logged_in(&app, &alice).await;
    let bobs = TestClient::logged_in(&app, &bob).await;

    let output = chalkbook(
        &app,
        &["user", "set-password", "Alice@example.test"],
        "from the admin\n",
    );

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(alices.get("/").await.status, StatusCode::SEE_OTHER);
    assert_eq!(bobs.get("/").await.status, StatusCode::OK);
    let email = &alice.user.email;
    assert_eq!(
        log_in_status(&app, email, alice.user.password).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        log_in_status(&app, email, "from the admin").await,
        StatusCode::SEE_OTHER
    );
}

#[tokio::test]
async fn set_password_refuses_a_short_password_and_changes_nothing() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let output = chalkbook(
        &app,
        &["user", "set-password", &alice.user.email],
        "1234567\n",
    );

    assert!(!output.status.success());
    let error = stderr(&output);
    assert!(
        error.contains("Password must be at least 8 characters"),
        "{error}"
    );
    assert_eq!(client.get("/").await.status, StatusCode::OK);
}

#[tokio::test]
async fn delete_removes_that_user_only() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let bob = app.load("user", "bob").await;
    let alices = TestClient::logged_in(&app, &alice).await;
    let bobs = TestClient::logged_in(&app, &bob).await;

    let output = chalkbook(&app, &["user", "delete", &alice.user.email], "");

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

    for command in ["set-password", "delete"] {
        for (email, expected) in [
            (
                "nobody@example.test",
                "there's no user with the email nobody@example.test",
            ),
            ("nobody", "`nobody` isn't an email address"),
        ] {
            let output = chalkbook(&app, &["user", command, email], "");

            assert!(!output.status.success(), "{command} {email}");
            let error = stderr(&output);
            assert!(error.contains(expected), "{command} {email}: {error}");
        }
    }
}
