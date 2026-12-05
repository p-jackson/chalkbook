//! In-process tests for `/`, `/healthz` and the document shell.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

mod support;

use scraper::Selector;
use support::TestApp;
use topcoat::router::StatusCode;

fn select(selector: &str) -> Selector {
    Selector::parse(selector).unwrap()
}

#[tokio::test]
async fn home_renders_inside_the_document_shell() {
    let app = TestApp::new().await;

    let response = app.get("/").await;

    assert_eq!(response.status, StatusCode::OK);
    let html = response.html();
    let title = html.select(&select("head > title")).next().unwrap();
    assert_eq!(title.text().collect::<String>(), "Chalkbook");
    assert!(html.select(&select("meta[name=viewport]")).next().is_some());
    let heading = html.select(&select("main h1")).next().unwrap();
    assert_eq!(heading.text().collect::<String>(), "Chalkbook");
}

#[tokio::test]
async fn the_stylesheet_is_served_with_the_theme() {
    let app = TestApp::new().await;
    let html = app.get("/").await.html();
    let href = html
        .select(&select("link[rel=stylesheet]"))
        .next()
        .unwrap()
        .attr("href")
        .unwrap()
        .to_owned();

    let css = app.get(&href).await;

    assert_eq!(css.status, StatusCode::OK);
    assert!(css.content_type.unwrap().starts_with("text/css"));
    assert!(css.body.contains("--background"), "theme tokens missing");
}

#[tokio::test]
async fn healthz_is_ok_when_the_database_answers() {
    let app = TestApp::new().await;

    let response = app.get("/healthz").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, "ok");
}

#[tokio::test]
async fn healthz_fails_when_the_database_is_unreachable() {
    let app = TestApp::new().await;
    app.pool.close().await;

    let response = app.get("/healthz").await;

    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn unknown_paths_are_not_found() {
    let app = TestApp::new().await;

    assert_eq!(app.get("/nope").await.status, StatusCode::NOT_FOUND);
}
