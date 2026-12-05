//! `/logout`.

use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient};

#[tokio::test]
async fn logging_out_ends_the_login_and_lands_on_the_login_page() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let stolen = client.copy();

    let response = client.post_form("/logout", &[]).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/login"));
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
    assert_eq!(
        stolen.get("/").await.status,
        StatusCode::SEE_OTHER,
        "the old cookie still works: the Login wasn't deleted"
    );
}

#[tokio::test]
async fn logging_out_leaves_other_browsers_logged_in() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let phone = TestClient::logged_in(&app, &alice).await;
    let laptop = TestClient::logged_in(&app, &alice).await;

    phone.post_form("/logout", &[]).await;

    assert_eq!(laptop.get("/").await.status, StatusCode::OK);
}

#[tokio::test]
async fn logging_out_when_logged_out_goes_to_the_login_page() {
    let app = TestApp::new().await;

    let response = app.client().post_form("/logout", &[]).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/login"));
}

#[tokio::test]
async fn logout_is_post_only() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/logout").await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(client.get("/").await.status, StatusCode::OK);
}
