//! In-process tests: every page, form and route through the real router, with
//! the document shell, `/healthz` and `/_playground` here and the account
//! pages in their own modules.
//!
//! `cargo xtask check` also runs this binary built without `test-support`, as
//! the production binary is, to check that the playground isn't there and the
//! session cookie is `__Host-session` with `Secure`.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

mod login;
mod logout;
mod signup;
mod support;

use support::{TestApp, TestClient, select};
use topcoat::router::StatusCode;

#[tokio::test]
async fn pages_render_inside_the_document_shell() {
    let app = TestApp::new().await;

    let response = app.get("/login").await;

    assert_eq!(response.status, StatusCode::OK);
    let html = response.html();
    let title = html.select(&select("head > title")).next().unwrap();
    assert_eq!(title.text().collect::<String>(), "Chalkbook");
    assert!(html.select(&select("meta[name=viewport]")).next().is_some());
    assert!(
        html.select(&select(r"head script[type=module][src]"))
            .next()
            .is_some(),
        "no runtime script"
    );
}

#[tokio::test]
async fn home_is_the_logged_in_users_placeholder() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.text("main h1").unwrap(), "Chalkbook");
    assert_eq!(
        response.text("main p").unwrap(),
        "Logged in as alice@example.test"
    );
    assert!(
        response
            .html()
            .select(&select(
                r#"form[method=post][action="/logout"] button[type=submit]"#
            ))
            .next()
            .is_some()
    );
}

#[tokio::test]
async fn the_stylesheet_is_served_with_the_theme() {
    let app = TestApp::new().await;
    let html = app.get("/login").await.html();
    let href = html
        .select(&select(
            r#"link[rel=stylesheet]:not([href^="/_topcoat/fonts/"])"#,
        ))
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
async fn the_font_is_served_by_the_app() {
    let app = TestApp::new().await;
    let html = app.get("/login").await.html();
    let href = html
        .select(&select(
            r#"link[rel=stylesheet][href^="/_topcoat/fonts/Geist-"]"#,
        ))
        .next()
        .unwrap()
        .attr("href")
        .unwrap()
        .to_owned();

    let css = app.get(&href).await;

    assert_eq!(css.status, StatusCode::OK);
    assert!(
        css.body.contains("font-family"),
        "no @font-face in {}",
        css.body
    );
    let font_url = css
        .body
        .split("url(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap()
        .trim_matches(['"', '\'']);
    assert!(
        font_url.starts_with('/'),
        "the font isn't self-hosted: {font_url}"
    );
    assert_eq!(app.get(font_url).await.status, StatusCode::OK);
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

/// `/_playground`, which only `test-support` builds serve.
#[cfg(feature = "test-support")]
mod playground {
    use super::*;

    #[tokio::test]
    async fn the_index_links_to_every_example() {
        let app = TestApp::new().await;

        let response = app.get("/_playground").await;

        assert_eq!(response.status, StatusCode::OK);
        let html = response.html();
        let links: Vec<String> = html
            .select(&select("main a"))
            .map(|link| link.attr("href").unwrap().to_owned())
            .collect();
        let expected: Vec<String> = ui::examples::all()
            .map(|example| format!("/_playground/{}", example.id()))
            .collect();
        assert_eq!(links, expected);
    }

    #[tokio::test]
    async fn every_example_renders_on_its_own_page() {
        let app = TestApp::new().await;

        for example in ui::examples::all() {
            let response = app.get(&format!("/_playground/{}", example.id())).await;

            assert_eq!(response.status, StatusCode::OK, "{}", example.id());
            let html = response.html();
            let wrapper = html
                .select(&select("[data-playground-example]"))
                .next()
                .unwrap();
            assert_eq!(
                wrapper.attr("data-playground-example"),
                Some(example.id().as_str())
            );
            assert!(
                wrapper.children().next().is_some(),
                "{} rendered nothing",
                example.id()
            );
        }
    }

    #[tokio::test]
    async fn unknown_examples_are_not_found() {
        let app = TestApp::new().await;

        for path in [
            "/_playground/stack/nope",
            "/_playground/nope/default",
            "/_playground/stack",
        ] {
            assert_eq!(app.get(path).await.status, StatusCode::NOT_FOUND, "{path}");
        }
    }
}

#[cfg(not(feature = "test-support"))]
#[tokio::test]
async fn the_playground_is_not_found_without_test_support() {
    let app = TestApp::new().await;

    assert_eq!(app.get("/_playground").await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get("/_playground/stack/default").await.status,
        StatusCode::NOT_FOUND
    );
}
