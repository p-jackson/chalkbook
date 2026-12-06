//! The app shell (#29): the tab roots' empty states, the tab bar on every
//! logged-in page, the Account avatar, `/account`, and back buttons.

use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, select};

/// Each tab's root: its path, title, and its empty state's heading.
const TAB_ROOTS: [(&str, &str, &str); 4] = [
    ("/", "Today", "No Workouts yet"),
    ("/sessions", "Sessions", "No Sessions yet"),
    ("/workouts", "Workouts", "No Workouts yet"),
    ("/progress", "Progress", "Nothing yet"),
];

/// Every logged-in page in this slice, and the tab it belongs to.
const PAGES: [(&str, &str); 5] = [
    ("/", "Today"),
    ("/sessions", "Sessions"),
    ("/workouts", "Workouts"),
    ("/progress", "Progress"),
    ("/account", "Today"),
];

/// The tab bar's links as (label, href, whether it's marked current).
fn tabs(response: &TestResponse) -> Vec<(String, String, bool)> {
    response
        .html()
        .select(&select(r#"nav[aria-label="Tabs"] a"#))
        .map(|link| {
            (
                link.text().collect::<String>().trim().to_owned(),
                link.attr("href").unwrap_or_default().to_owned(),
                link.attr("aria-current") == Some("page"),
            )
        })
        .collect()
}

/// The back button's (href, accessible label), if the page has one.
fn back(response: &TestResponse) -> Option<(String, String)> {
    let html = response.html();
    let link = html.select(&select(r#"a[aria-label^="Back"]"#)).next()?;
    Some((
        link.attr("href").unwrap_or_default().to_owned(),
        link.attr("aria-label").unwrap_or_default().to_owned(),
    ))
}

fn has(response: &TestResponse, selector: &str) -> bool {
    response.html().select(&select(selector)).next().is_some()
}

#[tokio::test]
async fn each_tab_root_shows_its_empty_state() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for (path, title, empty) in TAB_ROOTS {
        let response = client.get(path).await;

        assert_eq!(response.status, StatusCode::OK, "{path}");
        assert_eq!(response.text("main h1").as_deref(), Some(title), "{path}");
        assert_eq!(response.text("main h2").as_deref(), Some(empty), "{path}");
    }
}

#[tokio::test]
async fn every_page_links_to_every_tab_and_marks_its_own() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for (path, current) in PAGES {
        let response = client.get(path).await;

        let expected: Vec<(String, String, bool)> = [
            ("Today", "/"),
            ("Sessions", "/sessions"),
            ("Workouts", "/workouts"),
            ("Progress", "/progress"),
        ]
        .into_iter()
        .map(|(label, href)| (label.to_owned(), href.to_owned(), label == current))
        .collect();
        assert_eq!(tabs(&response), expected, "{path}");
    }
}

#[tokio::test]
async fn tab_roots_link_to_the_account_and_have_no_back_button() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for (path, _, _) in TAB_ROOTS {
        let response = client.get(path).await;

        let html = response.html();
        let avatar = html
            .select(&select(r#"header a[aria-label="Account"]"#))
            .next()
            .unwrap_or_else(|| panic!("{path} has no Account link"));
        assert_eq!(avatar.attr("href"), Some("/account"), "{path}");
        assert_eq!(avatar.text().collect::<String>().trim(), "A", "{path}");
        assert_eq!(back(&response), None, "{path}");
    }
}

#[tokio::test]
async fn the_account_page_shows_the_email_and_logs_out() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/account").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.text("main h1").as_deref(), Some("Account"));
    assert_eq!(
        response.text("main section p").as_deref(),
        Some("alice@example.test")
    );
    assert!(has(
        &response,
        r#"form[method=post][action="/logout"] button[type=submit]"#
    ));
    assert!(!has(&response, r#"a[aria-label="Account"]"#));
    assert_eq!(
        back(&response),
        Some(("/".to_owned(), "Back to Today".to_owned()))
    );
}

#[tokio::test]
async fn the_account_page_shows_only_its_own_users_email() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    app.load("user", "bob").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/account").await;

    assert!(response.body.contains("alice@example.test"));
    assert!(!response.body.contains("bob@example.test"));
}

#[tokio::test]
async fn a_local_back_overrides_the_parent() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for (back_param, expected) in [
        ("%2Fsessions", "/sessions"),
        ("%2Fworkouts%3Ftab%3D2", "/workouts?tab=2"),
    ] {
        let response = client.get(&format!("/account?back={back_param}")).await;

        assert_eq!(
            back(&response),
            Some((expected.to_owned(), "Back".to_owned())),
            "{back_param}"
        );
    }
}

#[tokio::test]
async fn a_back_that_leaves_the_site_falls_back_to_the_parent() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for back_param in [
        "https%3A%2F%2Fevil.example",
        "%2F%2Fevil.example",
        "%2F%5Cevil.example",
        "javascript%3Aalert(1)",
        "",
    ] {
        let response = client.get(&format!("/account?back={back_param}")).await;

        assert_eq!(response.status, StatusCode::OK, "{back_param}");
        assert_eq!(
            back(&response),
            Some(("/".to_owned(), "Back to Today".to_owned())),
            "{back_param}"
        );
    }
}

#[tokio::test]
async fn logged_out_visits_are_sent_to_log_in() {
    let app = TestApp::new().await;

    for (path, login) in [
        ("/sessions", "/login?next=%2Fsessions"),
        ("/workouts", "/login?next=%2Fworkouts"),
        ("/progress", "/login?next=%2Fprogress"),
        ("/account", "/login?next=%2Faccount"),
        (
            "/account?back=%2Fsessions",
            "/login?next=%2Faccount%3Fback%3D%252Fsessions",
        ),
    ] {
        let response = app.get(path).await;

        assert_eq!(response.status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(response.location.as_deref(), Some(login), "{path}");
    }
}
