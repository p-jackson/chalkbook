use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, field_error, select};

const LOAD_STEP_INVALID: &str = "Enter a number above 0 with at most 2 decimals, or leave it blank";

fn links(response: &TestResponse, section: &str) -> Vec<(String, String)> {
    let html = response.html();
    html.select(&select("main section"))
        .filter(|found| {
            found
                .select(&select("h2"))
                .any(|title| title.text().collect::<String>() == section)
        })
        .flat_map(|found| {
            found
                .select(&select("li a"))
                .map(|link| {
                    (
                        link.text().collect::<String>().trim().to_owned(),
                        link.attr("href").unwrap_or_default().to_owned(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn labels(response: &TestResponse, section: &str) -> Vec<String> {
    links(response, section)
        .into_iter()
        .map(|(label, _)| label)
        .collect()
}

fn has(response: &TestResponse, selector: &str) -> bool {
    response.html().select(&select(selector)).next().is_some()
}

fn exercise_path(handle: &fixtures::Handle, name: &str) -> String {
    let id = handle.exercises.get(name);
    format!("/exercises/{}", id.unwrap())
}

async fn save(client: &TestClient<'_>, path: &str, name: &str, load_step: &str) -> TestResponse {
    client
        .post_form(path, &[("name", name), ("load_step", load_step)])
        .await
}

#[tokio::test]
async fn progress_lists_active_exercises_then_archived_ones() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/progress").await;

    let link = |name: &str| (name.to_owned(), exercise_path(&alice, name));
    assert_eq!(
        links(&response, "Exercises"),
        [
            ("New Exercise".to_owned(), "/exercises/new".to_owned()),
            link("Bench Press"),
            link("Pull-Up"),
            link("Squat"),
        ]
    );
    assert_eq!(links(&response, "Archived"), [link("Good Morning")]);
}

#[tokio::test]
async fn progress_shows_only_the_users_own_exercises() {
    let app = TestApp::new().await;
    app.load("exercises", "alice").await;
    let bob = app.load("user", "bob").await;
    let client = TestClient::logged_in(&app, &bob).await;

    let response = client.get("/progress").await;

    assert_eq!(labels(&response, "Exercises"), ["New Exercise"]);
    assert_eq!(labels(&response, "Archived"), [""; 0]);
}

#[tokio::test]
async fn the_exercises_path_redirects_to_progress() {
    let app = TestApp::new().await;

    let response = app.get("/exercises").await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/progress"));
}

#[tokio::test]
async fn the_exercise_page_shows_its_settings_and_an_empty_history() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let squat = client.get(&exercise_path(&alice, "Squat")).await;
    let pull_up = client.get(&exercise_path(&alice, "Pull-Up")).await;

    assert_eq!(squat.status, StatusCode::OK);
    assert_eq!(squat.text("main h1").as_deref(), Some("Squat"));
    assert_eq!(
        squat.text("main section p").as_deref(),
        Some("No Sessions yet")
    );
    assert_eq!(squat.value("input[name=name]").as_deref(), Some("Squat"));
    assert_eq!(
        squat.value("input[name=load_step]").as_deref(),
        Some("1.25")
    );
    assert!(has(&squat, r#"a[href="/progress"][aria-label^="Back"]"#));
    assert_eq!(
        pull_up.value("input[name=load_step]").unwrap_or_default(),
        ""
    );
}

#[tokio::test]
async fn creating_an_exercise_opens_it() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = save(&client, "/exercises/new", "  Paused   Squat ", "2.50").await;

    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let page = client.get(&response.location.unwrap()).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Paused Squat"));
    assert_eq!(page.value("input[name=load_step]").as_deref(), Some("2.5"));
    let progress = client.get("/progress").await;
    assert_eq!(
        labels(&progress, "Exercises"),
        ["New Exercise", "Paused Squat"]
    );
}

#[tokio::test]
async fn saving_changes_the_name_and_load_step() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = save(
        &client,
        &exercise_path(&alice, "Squat"),
        "Low-Bar Squat",
        "",
    )
    .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let page = client.get(&response.location.unwrap()).await;
    assert_eq!(page.text("[role=status]").as_deref(), Some("Saved"));
    assert_eq!(page.text("main h1").as_deref(), Some("Low-Bar Squat"));
    assert_eq!(page.value("input[name=load_step]").unwrap_or_default(), "");
}

#[tokio::test]
async fn saving_keeps_where_back_goes() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let squat = exercise_path(&alice, "Squat");
    let page = client.get(&format!("{squat}?back=%2Fsessions")).await;
    let html = page.html();
    let form = html
        .select(&select("form:has(input[name=name])"))
        .next()
        .unwrap();

    let saved = save(&client, form.attr("action").unwrap(), "Squat", "5").await;

    let page = client.get(&saved.location.unwrap()).await;
    assert!(has(&page, r#"a[href="/sessions"][aria-label="Back"]"#));
}

#[tokio::test]
async fn bad_names_and_load_steps_are_refused_with_what_was_typed() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let too_long = "x".repeat(101);

    for path in [
        "/exercises/new".to_owned(),
        exercise_path(&alice, "Pull-Up"),
    ] {
        for (name, load_step, name_error, load_step_error) in [
            ("  ", "", Some("Enter a name"), None),
            (
                &too_long,
                "",
                Some("Name must be at most 100 characters"),
                None,
            ),
            (
                "sQuat",
                "",
                Some("You already have an Exercise called \u{201c}Squat\u{201d}"),
                None,
            ),
            ("Dip", "0", None, Some(LOAD_STEP_INVALID)),
            ("Dip", "1.255", None, Some(LOAD_STEP_INVALID)),
            ("", "heavy", Some("Enter a name"), Some(LOAD_STEP_INVALID)),
        ] {
            let response = save(&client, &path, name, load_step).await;

            let case = format!("{path} {name:?} {load_step:?}");
            assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{case}");
            assert_eq!(
                field_error(&response, "name").as_deref(),
                name_error,
                "{case}"
            );
            assert_eq!(
                field_error(&response, "load_step").as_deref(),
                load_step_error,
                "{case}"
            );
            assert_eq!(
                response.value("input[name=name]").unwrap_or_default(),
                name,
                "{case}"
            );
            assert_eq!(
                response.value("input[name=load_step]").unwrap_or_default(),
                load_step,
                "{case}"
            );
        }
    }
    let progress = client.get("/progress").await;
    assert_eq!(
        labels(&progress, "Exercises"),
        ["New Exercise", "Bench Press", "Pull-Up", "Squat"]
    );
}

#[tokio::test]
async fn an_archived_exercises_name_offers_to_unarchive_it() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let good_morning = exercise_path(&alice, "Good Morning");
    let unarchive = format!("{good_morning}/unarchive");

    for path in ["/exercises/new".to_owned(), exercise_path(&alice, "Squat")] {
        let response = save(&client, &path, "good morning", "").await;

        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        assert_eq!(
            field_error(&response, "name").as_deref(),
            Some("That name belongs to an archived Exercise"),
            "{path}"
        );
        assert!(
            has(
                &response,
                &format!(r#"form[method=post][action="{unarchive}"] button"#)
            ),
            "{path}"
        );
    }

    let response = client.post_form(&unarchive, &[]).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location, Some(good_morning));
    let progress = client.get("/progress").await;
    assert!(labels(&progress, "Exercises").contains(&"Good Morning".to_owned()));
    assert_eq!(labels(&progress, "Archived"), [""; 0]);
}

#[tokio::test]
async fn an_archived_exercises_page_offers_unarchive_in_place_of_remove() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for (name, unarchive, remove) in [("Good Morning", true, false), ("Squat", false, true)] {
        let path = exercise_path(&alice, name);
        let response = client.get(&path).await;

        for (action, offered) in [("unarchive", unarchive), ("remove", remove)] {
            assert_eq!(
                has(&response, &format!(r#"form[action="{path}/{action}"]"#)),
                offered,
                "{name} {action}"
            );
        }
    }
}

#[tokio::test]
async fn removing_an_unused_exercise_deletes_it() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let squat = exercise_path(&alice, "Squat");

    let response = client.post_form(&format!("{squat}/remove"), &[]).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.location.as_deref(), Some("/progress"));
    assert_eq!(client.get(&squat).await.status, StatusCode::NOT_FOUND);
    let progress = client.get("/progress").await;
    assert_eq!(
        labels(&progress, "Exercises"),
        ["New Exercise", "Bench Press", "Pull-Up"]
    );
    assert_eq!(labels(&progress, "Archived"), ["Good Morning"]);
}

#[tokio::test]
async fn removing_an_exercise_a_workout_plans_archives_it() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let squat = exercise_path(&alice, "Squat");

    let response = client.post_form(&format!("{squat}/remove"), &[]).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(client.get(&squat).await.status, StatusCode::OK);
    let progress = client.get("/progress").await;
    assert_eq!(labels(&progress, "Archived"), ["Good Morning", "Squat"]);
}

#[tokio::test]
async fn another_users_exercise_is_not_found_and_unchanged() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let bob = app.load("exercises", "bob").await;
    let client = TestClient::logged_in(&app, &bob).await;
    let squat = exercise_path(&alice, "Squat");
    let good_morning = exercise_path(&alice, "Good Morning");

    for response in [
        client.get(&squat).await,
        save(&client, &squat, "Mine now", "").await,
        save(&client, &squat, "", "").await,
        client.post_form(&format!("{squat}/remove"), &[]).await,
        client
            .post_form(&format!("{good_morning}/unarchive"), &[])
            .await,
    ] {
        assert_eq!(response.status, StatusCode::NOT_FOUND);
    }

    let client = TestClient::logged_in(&app, &alice).await;
    let progress = client.get("/progress").await;
    assert_eq!(
        labels(&progress, "Exercises"),
        ["New Exercise", "Bench Press", "Pull-Up", "Squat"]
    );
    assert_eq!(labels(&progress, "Archived"), ["Good Morning"]);
}

#[tokio::test]
async fn ids_that_arent_exercises_are_not_found() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    for id in ["0", "-1", "999999", "squat", "99999999999999999999"] {
        let response = client.get(&format!("/exercises/{id}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{id}");
    }
}

#[tokio::test]
async fn logged_out_requests_are_sent_to_log_in_and_change_nothing() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let squat = exercise_path(&alice, "Squat");
    let good_morning = exercise_path(&alice, "Good Morning");
    let id = alice.exercises["Squat"];
    let logged_out = app.client();

    for (response, login) in [
        (
            logged_out.get("/exercises/new").await,
            "/login?next=%2Fexercises%2Fnew".to_owned(),
        ),
        (
            logged_out.get(&squat).await,
            format!("/login?next=%2Fexercises%2F{id}"),
        ),
        (
            save(&logged_out, "/exercises/new", "Dip", "").await,
            "/login".to_owned(),
        ),
        (
            save(&logged_out, &squat, "Dip", "").await,
            "/login".to_owned(),
        ),
        (
            logged_out.post_form(&format!("{squat}/remove"), &[]).await,
            "/login".to_owned(),
        ),
        (
            logged_out
                .post_form(&format!("{good_morning}/unarchive"), &[])
                .await,
            "/login".to_owned(),
        ),
    ] {
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{login}");
        assert_eq!(response.location, Some(login));
    }

    let client = TestClient::logged_in(&app, &alice).await;
    let progress = client.get("/progress").await;
    assert_eq!(
        labels(&progress, "Exercises"),
        ["New Exercise", "Bench Press", "Pull-Up", "Squat"]
    );
    assert_eq!(labels(&progress, "Archived"), ["Good Morning"]);
}
