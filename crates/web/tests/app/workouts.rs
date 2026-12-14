use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, field_error, select};

const DAY_1: &str = "Powerlifting Day 1";
const DAY_2: &str = "Powerlifting Day 2";

fn workout_path(handle: &fixtures::Handle, name: &str) -> String {
    let id = handle.workouts.get(name);
    format!("/workouts/{}", id.unwrap())
}

fn one_line(text: impl Iterator<Item = impl AsRef<str>>) -> String {
    let text: String = text.map(|part| part.as_ref().to_owned()).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn rows(response: &TestResponse) -> Vec<String> {
    let html = response.html();
    html.select(&select("main li"))
        .map(|row| one_line(row.text()))
        .collect()
}

fn link_to(response: &TestResponse, label: &str) -> String {
    let html = response.html();
    let link = html
        .select(&select("main li a"))
        .find(|link| one_line(link.text()).starts_with(label));
    link.unwrap().attr("href").unwrap().to_owned()
}

fn has(response: &TestResponse, selector: &str) -> bool {
    response.html().select(&select(selector)).next().is_some()
}

fn pressed(response: &TestResponse, group: &str) -> Option<String> {
    response.text(&format!(
        r#"[role=group][aria-label="{group}"] [aria-pressed=true]"#
    ))
}

fn stepper(response: &TestResponse, label: &str) -> Option<String> {
    response.text(&format!(r#"form[aria-label="{label}"] output"#))
}

async fn follow(client: &TestClient<'_>, response: TestResponse) -> TestResponse {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let location = response.location.unwrap();
    client.get(location.split('#').next().unwrap()).await
}

async fn exercise(client: &TestClient<'_>, workout: &str, name: &str) -> String {
    link_to(&client.get(workout).await, name)
}

async fn set(client: &TestClient<'_>, workout: &str, name: &str, number: usize) -> String {
    let path = exercise(client, workout, name).await;
    link_to(&client.get(&path).await, &format!("Set {number}"))
}

async fn step(client: &TestClient<'_>, set: &str, field: &str, step: &str) -> TestResponse {
    client
        .post_form(set, &[("field", field), ("step", step)])
        .await
}

#[tokio::test]
async fn workouts_are_listed_with_what_follows_them() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let response = client.get("/workouts").await;

    assert_eq!(
        rows(&response),
        [
            "New Workout",
            "Arms Repeats",
            "Powerlifting Day 1 Next: Powerlifting Day 2",
            "Powerlifting Day 2 Next: Powerlifting Day 1",
        ]
    );
    assert_eq!(link_to(&response, "New Workout"), "/workouts/new");
    assert_eq!(link_to(&response, "Arms"), workout_path(&alice, "Arms"));
}

#[tokio::test]
async fn the_overview_shows_every_set_types_targets() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let day_1 = client.get(&workout_path(&alice, DAY_1)).await;
    let day_2 = client.get(&workout_path(&alice, DAY_2)).await;

    assert_eq!(day_1.text("main h1").as_deref(), Some(DAY_1));
    assert_eq!(
        rows(&day_1),
        [
            "Name Powerlifting Day 1",
            "Next Workout Powerlifting Day 2",
            "Squat 1–3 @8, 3 × Backoff 4–6 @8 · 85%",
            "Bench Press 3 × 3–5 @8",
            "Lat Pulldown Myo-rep 12–15 @9 + 4 × 5",
            "Add exercise",
            "Delete Workout",
        ]
    );
    assert!(rows(&day_2).contains(&"Leg Curl 2 × To Failure 10–15".to_owned()));
}

#[tokio::test]
async fn creating_a_workout_opens_it_empty() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;

    let created = client
        .post_form("/workouts/new", &[("name", "  Leg   Day ")])
        .await;

    let page = follow(&client, created).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Leg Day"));
    assert_eq!(
        rows(&page),
        [
            "Name Leg Day",
            "Next Workout None",
            "Add exercise",
            "Delete Workout"
        ]
    );
    assert!(!has(&page, r#"a[href$="edit=true"]"#));
}

#[tokio::test]
async fn bad_names_are_refused_with_what_was_typed() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let too_long = "x".repeat(101);

    for path in [
        "/workouts/new".to_owned(),
        format!("{}/name", workout_path(&alice, DAY_1)),
    ] {
        for (name, error) in [
            ("  ", "Enter a name"),
            (&too_long, "Name must be at most 100 characters"),
            (
                "aRMS",
                "You already have a Workout called \u{201c}Arms\u{201d}",
            ),
        ] {
            let response = client.post_form(&path, &[("name", name)]).await;

            assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
            assert_eq!(field_error(&response, "name").as_deref(), Some(error));
            assert_eq!(
                response.value("input[name=name]").unwrap_or_default(),
                name,
                "{path}"
            );
        }
    }
    assert_eq!(rows(&client.get("/workouts").await).len(), 4);
}

#[tokio::test]
async fn renaming_a_workout_shows_the_new_name_wherever_its_next() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let path = format!("{}/name", workout_path(&alice, DAY_2));
    let form = client.get(&path).await;
    assert_eq!(form.value("input[name=name]").as_deref(), Some(DAY_2));

    let saved = client.post_form(&path, &[("name", "Heavy Day")]).await;

    let page = follow(&client, saved).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Heavy Day"));
    let day_1 = client.get(&workout_path(&alice, DAY_1)).await;
    assert!(rows(&day_1).contains(&"Next Workout Heavy Day".to_owned()));
}

#[tokio::test]
async fn next_is_picked_from_none_itself_and_the_others() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let path = format!("{}/next", workout_path(&alice, DAY_1));
    let own_id = alice.workouts[DAY_1].to_string();
    let arms = alice.workouts["Arms"].to_string();

    let page = client.get(&path).await;
    assert_eq!(
        rows(&page),
        ["None", "This Workout (repeats)", "Arms", DAY_2]
    );
    assert_eq!(page.text("[aria-current=true]").as_deref(), Some(DAY_2));

    for (next, value, current) in [
        (own_id.as_str(), "Repeats", "This Workout (repeats)"),
        (&arms, "Arms", "Arms"),
        ("", "None", "None"),
    ] {
        let picked = client.post_form(&path, &[("next", next)]).await;

        let overview = follow(&client, picked).await;
        assert!(rows(&overview).contains(&format!("Next Workout {value}")));
        let page = client.get(&path).await;
        assert_eq!(page.text("[aria-current=true]").as_deref(), Some(current));
    }
    let unknown = client.post_form(&path, &[("next", "999999")]).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let garbage = client.post_form(&path, &[("next", "arms")]).await;
    assert_eq!(garbage.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn deleting_asks_first_and_names_the_workouts_it_followed() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let path = format!("{day_1}/delete");

    let page = client.get(&path).await;
    assert!(page.body.contains(&format!(
        "It will no longer be the next Workout after \u{201c}{DAY_2}\u{201d}."
    )));
    assert_eq!(client.get(&day_1).await.status, StatusCode::OK);

    let deleted = client.post_form(&path, &[]).await;

    assert_eq!(deleted.location.as_deref(), Some("/workouts"));
    assert_eq!(client.get(&day_1).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        rows(&client.get("/workouts").await),
        ["New Workout", "Arms Repeats", DAY_2]
    );
}

#[tokio::test]
async fn an_added_exercise_starts_with_one_empty_straight_set() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let arms = workout_path(&alice, "Arms");
    let dip = alice.exercises["Dip"].to_string();

    let added = client
        .post_form(&format!("{arms}/exercises/new"), &[("exercise", &dip)])
        .await;

    let page = follow(&client, added).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Dip"));
    assert_eq!(
        rows(&page),
        ["Exercise Dip", "Set 1 Straight any reps", "Add set"]
    );
    let overview = client.get(&arms).await;
    assert_eq!(
        rows(&overview).get(2..4),
        Some(
            &[
                "Dumbbell Curl 2 × 8–12 @8".to_owned(),
                "Dip any reps".to_owned()
            ][..]
        )
    );
}

#[tokio::test]
async fn the_picker_searches_and_offers_to_create_or_unarchive() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let picker = format!("{}/exercises/new", workout_path(&alice, "Arms"));

    for (query, expected) in [
        (
            "curl",
            &["Dumbbell Curl", "Leg Curl", "Create \u{201c}curl\u{201d}"][..],
        ),
        ("leg++curl+", &["Leg Curl"]),
        ("zercher", &["Create \u{201c}zercher\u{201d}"]),
        ("good+morning", &["Unarchive \u{201c}Good Morning\u{201d}"]),
        ("good", &["Create \u{201c}good\u{201d}"]),
    ] {
        let page = client.get(&format!("{picker}?q={query}")).await;

        assert_eq!(rows(&page), expected, "{query}");
    }
    assert_eq!(rows(&client.get(&picker).await).len(), 7);
    let too_long = client.get(&format!("{picker}?q={}", "x".repeat(101))).await;
    assert_eq!(rows(&too_long), [""; 0]);
    assert!(too_long.body.contains("No Exercises to show"));
}

#[tokio::test]
async fn the_picker_creates_and_unarchives_exercises() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let picker = format!("{}/exercises/new", workout_path(&alice, "Arms"));
    let good_morning = alice.exercises["Good Morning"].to_string();

    for (field, value, name) in [
        ("create", " Zercher  Squat", "Zercher Squat"),
        ("create", "dIP", "Dip"),
        ("unarchive", &good_morning, "Good Morning"),
    ] {
        let response = client.post_form(&picker, &[(field, value)]).await;

        let page = follow(&client, response).await;
        assert_eq!(page.text("main h1").as_deref(), Some(name));
    }
    let progress = client.get("/progress").await;
    for name in ["Good Morning", "Zercher Squat"] {
        assert!(rows(&progress).contains(&name.to_owned()), "{name}");
    }
}

#[tokio::test]
async fn creating_a_name_the_picker_cant_use_searches_for_it_again() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let picker = format!("{}/exercises/new", workout_path(&alice, "Arms"));

    let archived = client
        .post_form(&picker, &[("create", "good morning")])
        .await;
    let page = follow(&client, archived).await;
    assert_eq!(rows(&page), ["Unarchive \u{201c}Good Morning\u{201d}"]);

    let blank = client.post_form(&picker, &[("create", " ")]).await;
    assert_eq!(rows(&follow(&client, blank).await).len(), 7);
    let nothing = client.post_form(&picker, &[]).await;
    assert_eq!(nothing.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn an_archived_exercise_cant_be_picked_by_id() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let arms = workout_path(&alice, "Arms");
    let good_morning = alice.exercises["Good Morning"].to_string();

    let response = client
        .post_form(
            &format!("{arms}/exercises/new"),
            &[("exercise", &good_morning)],
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(rows(&client.get(&arms).await).len(), 5);
}

#[tokio::test]
async fn swapping_replaces_the_planned_exercise_and_keeps_its_sets() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let squat = exercise(&client, &day_1, "Squat").await;
    let dip = alice.exercises["Dip"].to_string();
    let picker = client.get(&format!("{squat}/swap?q=dip")).await;
    assert_eq!(rows(&picker), ["Dip"]);

    let swapped = client
        .post_form(&format!("{squat}/swap"), &[("exercise", &dip)])
        .await;

    let page = follow(&client, swapped).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Dip"));
    assert_eq!(client.get(&squat).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        rows(&client.get(&day_1).await).get(2).map(String::as_str),
        Some("Dip 1–3 @8, 3 × Backoff 4–6 @8 · 85%")
    );
}

#[tokio::test]
async fn edit_mode_reorders_and_removes_exercises() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let squat = exercise(&client, &day_1, "Squat").await;
    let bench = exercise(&client, &day_1, "Bench Press").await;
    let editing = client.get(&format!("{day_1}?edit=true")).await;
    assert!(has(&editing, r#"[aria-label="Move Squat up"][disabled]"#));
    assert!(has(
        &editing,
        r#"[aria-label="Move Lat Pulldown down"][disabled]"#
    ));

    let moved = client
        .post_form(&format!("{squat}/shift"), &[("direction", "down")])
        .await;
    let row = moved
        .location
        .as_deref()
        .unwrap()
        .split_once('#')
        .unwrap()
        .1;
    assert!(has(&editing, &format!("li[id={row}]")), "{row}");
    let page = follow(&client, moved).await;
    assert!(has(
        &page,
        r#"[aria-label="Move Bench Press up"][disabled]"#
    ));

    let removed = client.post_form(&format!("{bench}/remove"), &[]).await;
    assert_eq!(removed.location, Some(format!("{day_1}?edit=true")));
    assert_eq!(
        rows(&client.get(&day_1).await).get(2..4),
        Some(
            &[
                "Squat 1–3 @8, 3 × Backoff 4–6 @8 · 85%".to_owned(),
                "Lat Pulldown Myo-rep 12–15 @9 + 4 × 5".to_owned()
            ][..]
        )
    );
    let sideways = client
        .post_form(&format!("{squat}/shift"), &[("direction", "left")])
        .await;
    assert_eq!(sideways.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sets_are_added_duplicated_moved_and_deleted() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let squat = exercise(&client, &day_1, "Squat").await;
    let first = set(&client, &day_1, "Squat", 1).await;
    let (top, backoff) = ("1–3 @8", "Backoff 4–6 @8 · 85%");

    for (path, form, summary) in [
        (
            format!("{squat}/sets"),
            None,
            format!("{top}, 4 × {backoff}"),
        ),
        (
            format!("{first}/duplicate"),
            None,
            format!("2 × {top}, 4 × {backoff}"),
        ),
        (
            format!("{first}/shift"),
            Some(("direction", "down")),
            format!("2 × {top}, 4 × {backoff}"),
        ),
        (
            format!("{first}/shift"),
            Some(("direction", "down")),
            format!("{top}, {backoff}, {top}, 3 × {backoff}"),
        ),
        (
            format!("{first}/delete"),
            None,
            format!("{top}, 4 × {backoff}"),
        ),
    ] {
        let response = client.post_form(&path, form.as_slice()).await;

        follow(&client, response).await;
        assert_eq!(
            rows(&client.get(&day_1).await).get(2),
            Some(&format!("Squat {summary}")),
            "{path}"
        );
    }
    assert_eq!(client.get(&first).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_exercise_can_lose_its_last_set_and_start_again() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let pulldown = exercise(&client, &day_1, "Lat Pulldown").await;
    let only = set(&client, &day_1, "Lat Pulldown", 1).await;

    let removed = client.post_form(&format!("{only}/remove"), &[]).await;
    follow(&client, removed).await;
    assert!(rows(&client.get(&day_1).await).contains(&"Lat Pulldown No sets".to_owned()));
    assert_eq!(
        rows(&client.get(&pulldown).await),
        ["Exercise Lat Pulldown", "Add set"]
    );

    let added = client.post_form(&format!("{pulldown}/sets"), &[]).await;
    assert_eq!(
        rows(&follow(&client, added).await)
            .get(1)
            .map(String::as_str),
        Some("Set 1 Straight any reps")
    );
}

#[tokio::test]
async fn changing_type_shows_that_types_targets() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let path = set(&client, &workout_path(&alice, DAY_1), "Squat", 1).await;

    for (key, label, rpe_group, steppers) in [
        ("backoff", "Backoff", Some("RPE"), &["Percent of e1RM"][..]),
        (
            "myo_rep",
            "Myo-rep",
            Some("Activation RPE"),
            &["Reps each", "How many"],
        ),
        ("straight", "Straight", Some("RPE"), &[]),
        ("to_failure", "To Failure", None, &[]),
    ] {
        let changed = client
            .post_form(&format!("{path}/type"), &[("set_type", key)])
            .await;

        let page = follow(&client, changed).await;
        assert_eq!(pressed(&page, "Set Type").as_deref(), Some(label));
        assert_eq!(stepper(&page, "From").as_deref(), Some("1"), "{label}");
        assert_eq!(stepper(&page, "To").as_deref(), Some("3"), "{label}");
        for group in ["RPE", "Activation RPE"] {
            let expected = (rpe_group == Some(group)).then_some("8");
            assert_eq!(pressed(&page, group).as_deref(), expected, "{label}");
        }
        for name in ["Percent of e1RM", "Reps each", "How many"] {
            let expected = steppers.contains(&name).then_some("–");
            assert_eq!(stepper(&page, name).as_deref(), expected, "{label}");
        }
    }
    let unknown = client
        .post_form(&format!("{path}/type"), &[("set_type", "drop")])
        .await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn targets_step_up_down_and_clear() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let backoff = set(&client, &day_1, "Squat", 2).await;
    let myo_rep = set(&client, &day_1, "Lat Pulldown", 1).await;

    for (path, field, label, presses) in [
        (
            &backoff,
            "backoff_percent",
            "Percent of e1RM",
            [
                ("up", "86%"),
                ("down", "85%"),
                ("clear", "–"),
                ("up", "85%"),
            ],
        ),
        (
            &backoff,
            "reps_from",
            "From",
            [("down", "3"), ("down", "2"), ("clear", "–"), ("up", "5")],
        ),
        (
            &myo_rep,
            "mini_reps",
            "Reps each",
            [("up", "6"), ("down", "5"), ("clear", "–"), ("up", "5")],
        ),
        (
            &myo_rep,
            "mini_count",
            "How many",
            [("up", "5"), ("down", "4"), ("clear", "–"), ("up", "3")],
        ),
    ] {
        for (press, shown) in presses {
            let response = step(&client, path, field, press).await;

            let page = follow(&client, response).await;
            assert_eq!(stepper(&page, label).as_deref(), Some(shown), "{label}");
        }
    }
    for (field, press) in [("rpe", "up"), ("reps_to", "sideways")] {
        let response = step(&client, &backoff, field, press).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{field} {press}");
    }
}

#[tokio::test]
async fn a_rep_range_that_would_run_backwards_is_refused() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let path = set(&client, &workout_path(&alice, DAY_1), "Squat", 1).await;
    for _ in 0..2 {
        follow(&client, step(&client, &path, "reps_from", "up").await).await;
    }

    for (field, press) in [("reps_from", "up"), ("reps_to", "down")] {
        let response = step(&client, &path, field, press).await;

        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            response.text("[role=alert]").as_deref(),
            Some("From can\u{2019}t be more than To")
        );
    }
    let page = client.get(&path).await;
    assert_eq!(stepper(&page, "From").as_deref(), Some("3"));
    assert_eq!(stepper(&page, "To").as_deref(), Some("3"));
    assert_eq!(page.text("[role=alert]"), None);
}

#[tokio::test]
async fn the_rpe_target_is_picked_from_the_grid() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let path = set(&client, &workout_path(&alice, DAY_1), "Squat", 1).await;
    let rpe = format!("{path}/rpe");

    for (tenths, shown) in [("85", "8.5"), ("", "None"), ("100", "10")] {
        let picked = client.post_form(&rpe, &[("rpe_x10", tenths)]).await;

        let page = follow(&client, picked).await;
        assert_eq!(pressed(&page, "RPE").as_deref(), Some(shown));
    }
    for tenths in ["84", "55", "105", "8.5", "-1"] {
        let response = client.post_form(&rpe, &[("rpe_x10", tenths)]).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{tenths}");
    }
}

#[tokio::test]
async fn a_backoff_says_which_set_is_its_reference() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let last = set(&client, &day_1, "Squat", 4).await;
    let first = set(&client, &day_1, "Squat", 1).await;

    let page = client.get(&last).await;
    assert!(page.body.contains("Worked out from Set 1 (Straight)."));

    client
        .post_form(&format!("{first}/type"), &[("set_type", "backoff")])
        .await;
    let page = client.get(&last).await;
    assert!(page.body.contains("no earlier set to work from"));
}

type Write = (String, Vec<(&'static str, String)>);

async fn every_page_and_write(
    client: &TestClient<'_>,
    handle: &fixtures::Handle,
) -> (Vec<String>, Vec<Write>) {
    let day_1 = workout_path(handle, DAY_1);
    let squat = exercise(client, &day_1, "Squat").await;
    let set = set(client, &day_1, "Squat", 1).await;
    let dip = handle.exercises.get("Dip");
    let dip = dip.unwrap().to_string();
    let pages = vec![
        day_1.clone(),
        format!("{day_1}/name"),
        format!("{day_1}/next"),
        format!("{day_1}/delete"),
        format!("{day_1}/archive"),
        format!("{day_1}/exercises/new"),
        squat.clone(),
        format!("{squat}/swap"),
        set.clone(),
    ];
    let down = || vec![("direction", "down".to_owned())];
    let writes = vec![
        (
            format!("{day_1}/name"),
            vec![("name", "Mine now".to_owned())],
        ),
        (format!("{day_1}/next"), vec![("next", String::new())]),
        (format!("{day_1}/delete"), vec![]),
        (format!("{day_1}/archive"), vec![]),
        (format!("{day_1}/unarchive"), vec![]),
        (format!("{day_1}/begin"), vec![]),
        (
            format!("{day_1}/exercises/new"),
            vec![("exercise", dip.clone())],
        ),
        (format!("{squat}/swap"), vec![("exercise", dip)]),
        (format!("{squat}/shift"), down()),
        (format!("{squat}/remove"), vec![]),
        (format!("{squat}/sets"), vec![]),
        (
            set.clone(),
            vec![("field", "reps_to".to_owned()), ("step", "up".to_owned())],
        ),
        (
            format!("{set}/type"),
            vec![("set_type", "to_failure".to_owned())],
        ),
        (format!("{set}/rpe"), vec![("rpe_x10", "90".to_owned())]),
        (format!("{set}/duplicate"), vec![]),
        (format!("{set}/shift"), down()),
        (format!("{set}/remove"), vec![]),
        (format!("{set}/delete"), vec![]),
    ];
    (pages, writes)
}

async fn send(client: &TestClient<'_>, (path, form): &Write) -> TestResponse {
    let form: Vec<(&str, &str)> = form
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    client.post_form(path, &form).await
}

#[tokio::test]
async fn another_users_workout_is_not_found_and_unchanged() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let bob = app.load("workouts", "bob").await;
    let owner = TestClient::logged_in(&app, &alice).await;
    let other = TestClient::logged_in(&app, &bob).await;
    let (pages, writes) = every_page_and_write(&owner, &alice).await;
    let before = rows(&owner.get(&workout_path(&alice, DAY_1)).await);

    for page in &pages {
        assert_eq!(
            other.get(page).await.status,
            StatusCode::NOT_FOUND,
            "{page}"
        );
    }
    for write in &writes {
        let response = send(&other, write).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{write:?}");
    }

    assert_eq!(rows(&owner.get(&workout_path(&alice, DAY_1)).await), before);
    let bobs_list = rows(&other.get("/workouts").await);
    assert_eq!(bobs_list.len(), 4);
}

#[tokio::test]
async fn another_users_exercises_and_workouts_cant_be_picked() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let bob = app.load("workouts", "bob").await;
    let client = TestClient::logged_in(&app, &bob).await;
    let arms = workout_path(&bob, "Arms");
    let curl = exercise(&client, &arms, "Dumbbell Curl").await;
    let squat = alice.exercises["Squat"].to_string();
    let good_morning = alice.exercises["Good Morning"].to_string();
    let day_1 = alice.workouts[DAY_1].to_string();

    for (path, field, value) in [
        (format!("{arms}/exercises/new"), "exercise", &squat),
        (format!("{arms}/exercises/new"), "unarchive", &good_morning),
        (format!("{curl}/swap"), "exercise", &squat),
        (format!("{curl}/swap"), "unarchive", &good_morning),
        (format!("{arms}/next"), "next", &day_1),
    ] {
        let response = client.post_form(&path, &[(field, value)]).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path} {field}");
    }
}

#[tokio::test]
async fn ids_have_to_belong_to_each_other() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let arms = workout_path(&alice, "Arms");
    let squat = exercise(&client, &day_1, "Squat").await;
    let bench = exercise(&client, &day_1, "Bench Press").await;
    let squat_set = set(&client, &day_1, "Squat", 1).await;

    for path in [
        "/workouts/0".to_owned(),
        "/workouts/arms".to_owned(),
        format!("{day_1}/exercises/999999"),
        squat.replace(&day_1, &arms),
        squat_set.replace(&squat, &bench),
        format!("{squat}/sets/999999"),
    ] {
        assert_eq!(
            client.get(&path).await.status,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

#[tokio::test]
async fn logged_out_requests_are_sent_to_log_in_and_change_nothing() {
    let app = TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = TestClient::logged_in(&app, &alice).await;
    let logged_out = app.client();
    let (mut pages, mut writes) = every_page_and_write(&client, &alice).await;
    pages.extend(["/workouts".to_owned(), "/workouts/new".to_owned()]);
    writes.push((
        "/workouts/new".to_owned(),
        vec![("name", "Mine now".to_owned())],
    ));
    let before = rows(&client.get(&workout_path(&alice, DAY_1)).await);

    for page in &pages {
        let response = logged_out.get(page).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{page}");
        assert_eq!(
            response.location,
            Some(format!("/login?next={}", page.replace('/', "%2F")))
        );
    }
    for write in &writes {
        let response = send(&logged_out, write).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{write:?}");
        assert_eq!(response.location.as_deref(), Some("/login"), "{write:?}");
    }

    assert_eq!(
        rows(&client.get(&workout_path(&alice, DAY_1)).await),
        before
    );
    assert_eq!(rows(&client.get("/workouts").await).len(), 4);
}
