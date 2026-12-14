#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

mod account;
mod admin;
mod exercise_history;
mod exercises;
mod history;
mod icons;
mod login;
mod login_limit;
mod logout;
mod past_sessions;
mod sessions;
mod shell;
mod signup;
mod support;
mod workouts;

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
async fn pages_link_the_web_app_manifest() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for response in [app.get("/login").await, client.get("/workouts").await] {
        let html = response.html();
        let link = html
            .select(&select("head link[rel=manifest]"))
            .next()
            .unwrap();
        assert_eq!(link.attr("href"), Some("/manifest.webmanifest"));
    }
}

#[tokio::test]
async fn the_manifest_is_served_logged_out_and_scopes_the_web_app_to_the_whole_site() {
    let app = TestApp::new().await;

    let response = app.get("/manifest.webmanifest").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.content_type.as_deref(),
        Some("application/manifest+json")
    );
    let manifest: serde_json::Value = serde_json::from_str(&response.body).unwrap();
    assert_eq!(manifest["scope"], "/");
    assert_eq!(manifest["start_url"], "/");
    assert_eq!(manifest["display"], "standalone");
    assert_eq!(manifest["name"], "Chalkbook");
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
async fn wake_is_an_uncached_no_content_without_a_login() {
    let app = TestApp::new().await;

    let response = app.get("/wake").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    assert_eq!(response.cache_control.as_deref(), Some("no-store"));
    assert!(
        response.set_cookies.is_empty(),
        "{:?}",
        response.set_cookies
    );
    assert_eq!(response.body, "");
}

#[tokio::test]
async fn wake_answers_without_the_database() {
    let app = TestApp::new().await;
    app.pool.close().await;

    assert_eq!(app.get("/wake").await.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn wake_does_not_extend_a_login() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    app.set_now(support::now_plus(25 * support::HOUR_MILLIS));

    let woken = client.get("/wake").await;
    let page = client.get("/").await;

    assert_eq!(woken.status, StatusCode::NO_CONTENT);
    assert!(woken.set_cookies.is_empty(), "{:?}", woken.set_cookies);
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.set_cookies.len(), 1, "the wake used up the extension");
}

#[tokio::test]
async fn the_document_shell_wakes_the_machine_when_the_tab_is_shown() {
    let app = TestApp::new().await;

    let response = app.get("/login").await;

    let html = response.html();
    let wake = html
        .select(&select("head script:not([src])"))
        .map(|script| script.text().collect::<String>())
        .find(|script| script.contains("fetch(\"/wake\""))
        .unwrap_or_else(|| panic!("no wake script in {}", response.body));
    assert!(wake.contains("visibilitychange"), "{wake}");
    assert!(wake.contains("pageshow"), "{wake}");
}

#[tokio::test]
async fn unknown_paths_are_not_found() {
    let app = TestApp::new().await;

    assert_eq!(app.get("/nope").await.status, StatusCode::NOT_FOUND);
}

#[cfg(feature = "test-support")]
#[tokio::test]
async fn a_frozen_clock_can_be_moved() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let after_the_login_expires = support::now_plus(30 * support::DAY_MILLIS).unix_millis();

    let response = app
        .client()
        .post_form("/_clock", &[("now", &after_the_login_expires.to_string())])
        .await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    assert_eq!(client.get("/").await.status, StatusCode::SEE_OTHER);
}

#[cfg(not(feature = "test-support"))]
#[tokio::test]
async fn the_clock_cant_be_moved_without_test_support() {
    let app = TestApp::new().await;

    let response = app.client().post_form("/_clock", &[("now", "0")]).await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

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
