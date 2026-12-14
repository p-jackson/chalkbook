use domain::model::{Instant, SessionId, UserId};
use topcoat::router::StatusCode;
use ui::blocks::session_chart::NOT_ENOUGH;

use crate::{
    sessions::logged_in,
    support::{TestApp, TestResponse, select},
};

fn exercise_path(handle: &fixtures::Handle, name: &str) -> String {
    let id = handle.exercises.get(name);
    format!("/exercises/{}", id.unwrap())
}

fn texts(response: &TestResponse, selector: &str) -> Vec<String> {
    response
        .html()
        .select(&select(selector))
        .map(|found| {
            let words = found.text().flat_map(str::split_whitespace);
            words.collect::<Vec<_>>().join(" ")
        })
        .collect()
}

fn attrs(response: &TestResponse, selector: &str, name: &str) -> Vec<String> {
    response
        .html()
        .select(&select(selector))
        .map(|found| found.attr(name).unwrap_or_default().to_owned())
        .collect()
}

fn chart_titles(response: &TestResponse, chart: usize) -> Vec<String> {
    texts(
        response,
        &format!("main figure:nth-of-type({chart}) g[tabindex] > title"),
    )
}

#[tokio::test]
async fn an_exercises_history_charts_the_last_12_weeks_and_lists_its_recent_sessions() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let client = logged_in(&app, &alice).await;
    let squat = exercise_path(&alice, "Squat");

    let page = client.get(&squat).await;

    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(
        texts(&page, "main figcaption"),
        ["Best ≈e1RM", "Volume Load (kg)"]
    );
    let best = chart_titles(&page, 1);
    assert_eq!(best.len(), 10, "11 Sessions in range, one without an e1RM");
    assert_eq!(
        best.last().map(String::as_str),
        Some("1 Jan · Ad hoc Session: ≈e1RM 192")
    );
    assert!(
        !best.iter().any(|title| title.starts_with("11 Dec")),
        "{best:?}"
    );
    let volume_load = chart_titles(&page, 2);
    assert_eq!(volume_load.len(), 11);
    assert_eq!(
        volume_load.last().map(String::as_str),
        Some("1 Jan · Ad hoc Session: Volume Load 1,945 kg")
    );

    let rows = texts(&page, "main section:nth-of-type(2) li");
    assert_eq!(rows.len(), 10, "{rows:?}");
    assert_eq!(
        rows.first().map(String::as_str),
        Some("1 Jan · Ad hoc Session 165×3 @8.5, 145×5 @8, 145×5 @8")
    );
    assert_eq!(
        rows.get(3).map(String::as_str),
        Some("11 Dec 2025 · Ad hoc Session 157.5×3, 137.5×5, 137.5×5")
    );
    let first_session = alice.sessions["days-4"];
    assert_eq!(
        attrs(&page, "main section:nth-of-type(2) li a", "href").first(),
        Some(&format!("/sessions/{first_session}"))
    );
}

#[tokio::test]
async fn the_range_links_mark_the_current_range_and_keep_where_back_goes() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let client = logged_in(&app, &alice).await;
    let squat = exercise_path(&alice, "Squat");

    let default = client.get(&squat).await;
    let year = client
        .get(&format!("{squat}?back=%2Fsessions&range=1y"))
        .await;

    assert_eq!(
        texts(&default, r#"nav[aria-label="Range"] a"#),
        ["12 wk", "6 mo", "1 yr", "All"]
    );
    assert_eq!(
        attrs(&default, r#"nav[aria-label="Range"] a"#, "href"),
        [
            squat.clone(),
            format!("{squat}?range=6m"),
            format!("{squat}?range=1y"),
            format!("{squat}?range=all"),
        ]
    );
    assert_eq!(
        texts(
            &default,
            r#"nav[aria-label="Range"] a[aria-current="page"]"#
        ),
        ["12 wk"]
    );
    assert_eq!(
        texts(&year, r#"nav[aria-label="Range"] a[aria-current="page"]"#),
        ["1 yr"]
    );
    assert_eq!(
        attrs(&year, r#"nav[aria-label="Range"] a"#, "href").first(),
        Some(&format!("{squat}?back=%2Fsessions"))
    );
    assert_eq!(chart_titles(&year, 2).len(), 14);
}

#[tokio::test]
async fn fewer_than_two_values_in_range_says_so_until_a_longer_range_has_them() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let client = logged_in(&app, &alice).await;
    let deadlift = exercise_path(&alice, "Deadlift");

    for path in [deadlift.clone(), format!("{deadlift}?range=nope")] {
        let page = client.get(&path).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert_eq!(
            texts(&page, "main figure p"),
            [NOT_ENOUGH, NOT_ENOUGH],
            "{path}"
        );
        assert_eq!(texts(&page, "main section:nth-of-type(2) li").len(), 2);
    }

    let half_year = client.get(&format!("{deadlift}?range=6m")).await;
    assert_eq!(texts(&half_year, "main figure p"), Vec::<String>::new());
    assert_eq!(
        chart_titles(&half_year, 1),
        [
            "28 Aug 2025 · Ad hoc Session: ≈e1RM 198",
            "27 Nov 2025 · Ad hoc Session: ≈e1RM 209",
        ]
    );
}

#[tokio::test]
async fn an_exercise_without_a_load_charts_the_most_reps_and_no_volume_load() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let client = logged_in(&app, &alice).await;

    let dip = client.get(&exercise_path(&alice, "Dip")).await;

    assert_eq!(texts(&dip, "main figcaption"), ["Most reps"]);
    assert_eq!(
        chart_titles(&dip, 1),
        [
            "4 Dec 2025 · Ad hoc Session: 9 reps",
            "18 Dec 2025 · Ad hoc Session: 11 reps",
            "1 Jan · Ad hoc Session: 12 reps",
        ]
    );
}

#[tokio::test]
async fn a_deleted_session_leaves_the_history_and_progress() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let client = logged_in(&app, &alice).await;
    let mut tx = db::write_tx(&app.pool).await.unwrap();
    let deleted = db::sessions::delete(
        &mut tx,
        UserId::new(alice.user.id),
        SessionId::new(alice.sessions["days-4"]),
        Instant::from_unix_millis(fixtures::NOW.unix_millis()),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(deleted);

    let squat = client.get(&exercise_path(&alice, "Squat")).await;
    let progress = client.get("/progress").await;

    let rows = texts(&squat, "main section:nth-of-type(2) li");
    assert!(rows[0].starts_with("25 Dec 2025 · "), "{rows:?}");
    assert_eq!(chart_titles(&squat, 2).len(), 10);
    assert!(
        texts(&progress, "main li")
            .contains(&"Squat Last done 25 Dec 2025, Best ≈e1RM 189".to_owned()),
        "{:?}",
        texts(&progress, "main li")
    );
}

#[tokio::test]
async fn progress_rows_show_when_each_exercise_was_last_done_and_its_best() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let bob = app.load("exercise-history", "bob").await;
    let client = logged_in(&app, &alice).await;

    let progress = client.get("/progress").await;

    let rows = texts(&progress, "main section:first-of-type li");
    for row in [
        "Bench Press",
        "Deadlift Last done 27 Nov 2025, Best ≈e1RM 209",
        "Dip Last done 1 Jan, Best 12 reps",
        "Squat Last done 1 Jan, Best ≈e1RM 192",
    ] {
        assert!(rows.contains(&row.to_owned()), "{row} not in {rows:?}");
    }
    let bobs_squat = client.get(&exercise_path(&bob, "Squat")).await;
    assert_eq!(bobs_squat.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_logged_out_range_is_sent_to_log_in() {
    let app = TestApp::new().await;
    let alice = app.load("exercise-history", "alice").await;
    let id = alice.exercises["Squat"];

    let response = app.client().get(&format!("/exercises/{id}?range=6m")).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.location,
        Some(format!("/login?next=%2Fexercises%2F{id}%3Frange%3D6m"))
    );
}
