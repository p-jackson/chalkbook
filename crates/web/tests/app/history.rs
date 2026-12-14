use topcoat::router::StatusCode;

use crate::{
    sessions::{
        exercise_id, has, log, logged_in, one_line, overview, save_set, session, session_path,
    },
    support::{TestApp, TestResponse, select},
};

const SQUAT_LAST_TIME: &str = "Last time 4 Jan · Ad hoc Session: 100×5 @8 · 100×5 @8.5";
const SQUAT_BEST: &str = "Best 100 × 5+ · ≈e1RM 123";

fn history_lines(response: &TestResponse, exercise: &str) -> Vec<String> {
    let html = response.html();
    let Some(section) = html.select(&select("section")).find(|found| {
        let heading = found.select(&select("h2")).next();
        heading.is_some_and(|heading| heading.text().collect::<String>() == exercise)
    }) else {
        return Vec::new();
    };
    section
        .select(&select("dl > div"))
        .map(|line| {
            let words = line.text().flat_map(str::split_whitespace);
            words.collect::<Vec<_>>().join(" ")
        })
        .collect()
}

fn box_handler(response: &TestResponse, label: &str) -> String {
    let html = response.html();
    let selector = select(&format!(r#"main button[aria-label="{label}"]"#));
    let found = html.select(&selector).next();
    let handler = found.and_then(|button| button.attr("data-topcoat-on:click"));
    handler.unwrap_or_default().to_owned()
}

fn same_as_last(text: &str) -> String {
    format!(r#""same_as_last":{{"t":"Record","v":{{"text":"{text}""#)
}

#[tokio::test]
async fn each_exercise_shows_its_last_time_and_best_and_a_never_done_one_nothing() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");

    let page = client.get(&session_path(today)).await;
    let shard = overview(&client, today).await;

    for response in [&page, &shard] {
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        assert_eq!(
            history_lines(response, "Squat"),
            [SQUAT_LAST_TIME, SQUAT_BEST]
        );
        assert_eq!(history_lines(response, "Bench Press"), Vec::<String>::new());
    }
}

#[tokio::test]
async fn each_box_carries_the_set_at_its_position_in_last_time_and_the_best() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;

    let page = client.get(&session_path(session(&alice, "today"))).await;

    let first = box_handler(&page, "Set 1: 100 kg × 5 @8");
    assert!(first.contains(&same_as_last("100×5 @8")), "{first}");
    assert!(
        first.contains(r#""best":"100 × 5+ · ≈e1RM 123""#),
        "{first}"
    );
    let second = box_handler(&page, "Set 2: empty");
    assert!(second.contains(&same_as_last("100×5 @8.5")), "{second}");
    assert!(
        second.contains(r#""rpe":{"t":"i64","bits":64,"v":"85"}"#),
        "{second}"
    );
    let bench = box_handler(&page, "Set 1: empty");
    assert!(bench.contains(&same_as_last("")), "{bench}");
    assert!(bench.contains(r#""best":"""#), "{bench}");
}

#[tokio::test]
async fn saving_hands_back_the_next_sets_same_as_last_and_best() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let first = log(&app, &alice, today).await.exercises[0].sets[0].id;

    let saved = save_set(&client, first, 102_500, 5, 85).await;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert!(
        saved.body.contains(&same_as_last("100×5 @8.5")),
        "{}",
        saved.body
    );
    assert!(
        saved.body.contains(r#""best":"100 × 5+ · ≈e1RM 123""#),
        "{}",
        saved.body
    );
    let page = client.get(&session_path(today)).await;
    assert_eq!(
        history_lines(&page, "Squat"),
        [SQUAT_LAST_TIME, SQUAT_BEST],
        "today's Sets don't feed either"
    );
}

#[tokio::test]
async fn a_finished_session_shows_no_history() {
    let app = TestApp::new().await;
    let alice = app.load("session-history", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");

    for path in [
        session_path(yesterday),
        format!("{}?edit=true", session_path(yesterday)),
    ] {
        let page = client.get(&path).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(!has(&page, "main section dl"), "{path}");
        let handler = box_handler(&page, "Set 1: 100 kg × 5 @8");
        assert!(handler.contains(&same_as_last("")), "{path}: {handler}");
    }
}

#[tokio::test]
async fn an_exercises_name_links_to_it_and_back_to_the_session() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let squat = exercise_id(&alice, "Squat");

    let page = client.get(&session_path(today)).await;

    let link = format!("/exercises/{squat}?back=%2Fsessions%2F{}", today.get());
    let heading = format!(r#"main section h2 a[href="{link}"]"#);
    assert_eq!(one_line(&page, &heading).as_deref(), Some("Squat"));
    let exercise = client.get(&link).await;
    assert_eq!(exercise.text("main h1").as_deref(), Some("Squat"));
    let back = format!(r#"a[href="/sessions/{}"][aria-label="Back"]"#, today.get());
    assert!(has(&exercise, &back), "{}", exercise.body);

    let yesterday = session(&alice, "yesterday");
    let editing = client
        .get(&format!("{}?edit=true", session_path(yesterday)))
        .await;
    let back_to_editing = format!(
        r#"main section h2 a[href="/exercises/{squat}?back=%2Fsessions%2F{}%3Fedit%3Dtrue"]"#,
        yesterday.get()
    );
    assert!(has(&editing, &back_to_editing), "{}", editing.body);
}
