use domain::{
    model::{Kg, SessionId, SetId, SetType},
    session::Log,
};
use topcoat::router::StatusCode;

use crate::support::{TestApp, TestClient, TestResponse, select};

const UTC_OFFSET: &str = "780";

const THIRTEEN_MINI_SETS: [i64; 13] = [4; 13];

pub(crate) async fn logged_in<'a>(app: &'a TestApp, handle: &fixtures::Handle) -> TestClient<'a> {
    let client = TestClient::logged_in(app, handle).await;
    client.set_cookie("utc_offset", UTC_OFFSET);
    client
}

pub(crate) fn session(handle: &fixtures::Handle, label: &str) -> SessionId {
    let id = handle.sessions.get(label);
    SessionId::new(*id.unwrap())
}

pub(crate) fn exercise_id(handle: &fixtures::Handle, name: &str) -> String {
    let id = handle.exercises.get(name);
    id.unwrap().to_string()
}

pub(crate) fn session_path(id: SessionId) -> String {
    format!("/sessions/{}", id.get())
}

pub(crate) async fn log(app: &TestApp, handle: &fixtures::Handle, id: SessionId) -> Log {
    db::sessions::log(&app.pool, handle.user_id(), id)
        .await
        .unwrap()
        .unwrap()
}

pub(crate) async fn set_ids(app: &TestApp, handle: &fixtures::Handle, id: SessionId) -> Vec<SetId> {
    let log = log(app, handle, id).await;
    let sets = log.exercises.iter().flat_map(|exercise| &exercise.sets);
    sets.map(|set| set.id).collect()
}

pub(crate) fn int(value: i64) -> String {
    format!(r#"{{"t":"i64","bits":64,"v":"{value}"}}"#)
}

pub(crate) async fn save_set(
    client: &TestClient<'_>,
    set: SetId,
    load: i64,
    reps: i64,
    rpe: i64,
) -> TestResponse {
    let draft = Draft {
        load,
        reps,
        rpe,
        ..Draft::EMPTY
    };
    save_draft(client, set, &draft).await
}

struct Draft {
    load: i64,
    reps: i64,
    rpe: i64,
    partial_reps: i64,
    mini_sets: &'static [i64],
    mini_set: i64,
}

impl Draft {
    const EMPTY: Self = Self {
        load: 0,
        reps: -1,
        rpe: 0,
        partial_reps: -1,
        mini_sets: &[],
        mini_set: -1,
    };
}

fn ints(values: &[i64]) -> String {
    let listed: Vec<String> = values.iter().copied().map(int).collect();
    format!(r#"{{"t":"Vec","bits":64,"v":[{}]}}"#, listed.join(","))
}

async fn save_draft(client: &TestClient<'_>, set: SetId, draft: &Draft) -> TestResponse {
    let numbers = [
        set.get(),
        draft.load,
        draft.reps,
        draft.rpe,
        draft.partial_reps,
    ]
    .map(int);
    let args = format!(
        "{},{},{}",
        numbers.join(","),
        ints(draft.mini_sets),
        int(draft.mini_set)
    );
    client
        .post_json("/rpc/save-set", &format!("[{args}]"), &[])
        .await
}

async fn change_type(client: &TestClient<'_>, set: SetId, code: &str) -> TestResponse {
    let body = format!(r#"[{},"{code}"]"#, int(set.get()));
    client.post_json("/rpc/set-type", &body, &[]).await
}

async fn add_set(client: &TestClient<'_>, session_exercise: i64) -> TestResponse {
    let body = format!("[{}]", int(session_exercise));
    client.post_json("/rpc/add-set", &body, &[]).await
}

fn same_as_last_none() -> String {
    format!(
        r#"{{"t":"Record","v":{{"text":"","load":{},"reps":{},"rpe":{},"partial_reps":{},"mini_sets":{}}}}}"#,
        int(0),
        int(-1),
        int(0),
        int(-1),
        ints(&[]),
    )
}

pub(crate) fn signal(id: u8, value: &str) -> String {
    format!(r#"{{"t":"Signal","id":"{id:032x}","v":{value}}}"#)
}

pub(crate) async fn overview(client: &TestClient<'_>, session: SessionId) -> TestResponse {
    let fields = [
        ("open", "false".to_owned()),
        ("set", int(0)),
        ("exercise", r#""""#.to_owned()),
        ("number", int(0)),
        ("extra", "false".to_owned()),
        ("set_type", int(0)),
        ("target", r#""""#.to_owned()),
        ("load_step", int(500)),
        ("load", int(0)),
        ("load_decimals", int(-1)),
        ("reps", int(-1)),
        ("rpe", int(0)),
        ("partial_reps", int(-1)),
        ("mini_sets", ints(&[])),
        ("mini_set", int(-1)),
        ("estimate", r#""""#.to_owned()),
        ("edited", "false".to_owned()),
        ("suggestion", r#""""#.to_owned()),
        ("suggested_load", int(0)),
        ("best", r#""""#.to_owned()),
        ("same_as_last", same_as_last_none()),
        ("field", int(0)),
        ("fresh", "true".to_owned()),
    ];
    let sheet = fields
        .iter()
        .zip(1..)
        .map(|((name, value), id)| format!(r#""{name}":{}"#, signal(id, value)))
        .collect::<Vec<_>>()
        .join(",");
    let body = format!(
        r#"{{"args":[{},false,{},{},{{"t":"Record","v":{{{sheet}}}}}],"signals":{{}}}}"#,
        int(session.get()),
        int(1),
        signal(99, &int(1)),
    );
    client
        .post_json(
            "/shards/session-overview",
            &body,
            &[("x-topcoat-identity", "mkc4k4W75zul99T5YouE4w")],
        )
        .await
}

pub(crate) fn box_labels(response: &TestResponse) -> Vec<String> {
    response
        .html()
        .select(&select(r#"main button[aria-label^="Set "]"#))
        .map(|found| found.attr("aria-label").unwrap_or_default().to_owned())
        .collect()
}

pub(crate) fn one_line(response: &TestResponse, selector: &str) -> Option<String> {
    let html = response.html();
    let found = html.select(&select(selector)).next()?;
    let words = found.text().flat_map(str::split_whitespace);
    Some(words.collect::<Vec<_>>().join(" "))
}

pub(crate) fn has(response: &TestResponse, selector: &str) -> bool {
    response.html().select(&select(selector)).next().is_some()
}

pub(crate) async fn follow(client: &TestClient<'_>, response: TestResponse) -> TestResponse {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let location = response.location.unwrap();
    client.get(location.split('#').next().unwrap()).await
}

#[tokio::test]
async fn logged_out_requests_are_refused_and_change_nothing() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let today = session(&alice, "today");
    let set = set_ids(&app, &alice, today).await[1];
    let logged_out = app.client();
    let before = log(&app, &alice, today).await;

    let page = logged_out.get(&session_path(today)).await;
    assert_eq!(page.status, StatusCode::SEE_OTHER);
    assert!(page.location.unwrap().starts_with("/login"));
    for response in [
        save_set(&logged_out, set, 100_000, 5, 80).await,
        change_type(&logged_out, set, "1").await,
        add_set(&logged_out, before.exercises[0].id.get()).await,
        overview(&logged_out, today).await,
    ] {
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{}",
            response.body
        );
    }
    for path in [
        "/sessions".to_owned(),
        format!("{}/start", session_path(today)),
        format!("{}/finish", session_path(today)),
    ] {
        let response = logged_out.post_form(&path, &[]).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(response.location.as_deref(), Some("/login"), "{path}");
    }
    assert_eq!(log(&app, &alice, today).await, before);
}

#[tokio::test]
async fn today_opens_the_unfinished_session() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;

    let response = client.get("/").await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.location,
        Some(session_path(session(&alice, "today")))
    );
}

#[tokio::test]
async fn today_offers_an_empty_session_and_shows_the_last_finished_one() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;

    let response = client.get("/").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        one_line(&response, r#"form[action="/sessions"] button"#).as_deref(),
        Some("Start an empty Session")
    );
    assert_eq!(
        one_line(&response, "main li").as_deref(),
        Some("Ad hoc Session Sun 4 Jan · 21:00–21:45, 2 sets")
    );
    let yesterday = session_path(session(&alice, "yesterday"));
    assert!(has(&response, &format!(r#"main li a[href="{yesterday}"]"#)));
}

#[tokio::test]
async fn starting_an_empty_session_opens_it_and_a_second_opens_the_same_one() {
    let app = TestApp::new().await;
    let alice = app.load("user", "alice").await;
    let client = logged_in(&app, &alice).await;

    let created = client.post_form("/sessions", &[]).await;
    let again = client.post_form("/sessions", &[]).await;

    assert_eq!(created.location, again.location);
    let page = follow(&client, created).await;
    assert_eq!(page.text("main h1").as_deref(), Some("Ad hoc Session"));
    assert_eq!(
        page.text("main p").as_deref(),
        Some("Not started · 0/0 sets")
    );
    assert!(has(&page, r#"form[action$="/start"] button"#));
    assert!(has(&page, r#"form[action$="/finish"] button[disabled]"#));
    assert!(
        !has(&page, r#"a[aria-label^="Resume"]"#),
        "no bar on its own page"
    );
    assert!(!has(&page, r#"a[aria-label^="Back"]"#));
    assert!(!has(&page, r#"a[href="/account"]"#));
}

#[tokio::test]
async fn the_session_page_shows_each_exercises_sets_as_boxes() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;

    let response = client.get(&session_path(session(&alice, "today"))).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.text("main p").as_deref(),
        Some("Started 21:30 · 1/3 sets")
    );
    assert_eq!(
        box_labels(&response),
        ["Set 1: 100 kg × 5 @8", "Set 2: empty", "Set 1: empty"]
    );
    let sections: Vec<String> = response
        .html()
        .select(&select("main section h2"))
        .map(|heading| heading.text().collect())
        .collect();
    assert_eq!(sections, ["Exercises", "Squat", "Bench Press"]);
    assert!(has(&response, r#"[role="dialog"][hidden]"#));
}

#[tokio::test]
async fn the_overview_shard_renders_the_boxes() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;

    let response = overview(&client, session(&alice, "today")).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(
        response.body.contains("Set 1: 100 kg × 5 @8"),
        "{}",
        response.body
    );
}

#[tokio::test]
async fn saving_a_set_stamps_it_and_hands_back_the_next_box() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let sets = set_ids(&app, &alice, today).await;

    let response = save_set(&client, sets[1], 102_500, 3, 85).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(
        response.body.contains(r#""ask_to_start":false"#),
        "{}",
        response.body
    );
    assert!(
        response.body.contains(r#""exercise":"Bench Press""#),
        "{}",
        response.body
    );
    let saved = log(&app, &alice, today).await.exercises[0].sets[1].clone();
    assert_eq!(saved.done.reps, Some(3));
    assert_eq!(
        saved.done.load.map(|load| load.to_string()).as_deref(),
        Some("102.5")
    );
    assert_eq!(
        saved.logged.map(domain::session::time_of_day).as_deref(),
        Some("22:00")
    );

    let last = save_set(&client, sets[2], 0, 0, 0).await;
    assert!(
        last.body.contains(r#""next":{"t":"Option","v":null}"#),
        "{}",
        last.body
    );
}

#[tokio::test]
async fn filling_a_set_before_start_asks_to_start() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = client.post_form("/sessions", &[]).await.location.unwrap();
    let squat = exercise_id(&alice, "Squat");
    client
        .post_form(&format!("{path}/exercises/new"), &[("exercise", &squat)])
        .await;
    let id = SessionId::new(path.rsplit('/').next().unwrap().parse().unwrap());
    let set = set_ids(&app, &alice, id).await[0];

    let only_load = save_set(&client, set, 100_000, -1, 0).await;
    let filled = save_set(&client, set, 100_000, 5, 0).await;

    assert!(
        only_load.body.contains(r#""ask_to_start":false"#),
        "{}",
        only_load.body
    );
    assert!(
        filled.body.contains(r#""ask_to_start":true"#),
        "{}",
        filled.body
    );
}

#[tokio::test]
async fn values_outside_what_a_set_records_are_refused() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let set = set_ids(&app, &alice, today).await[1];
    let before = log(&app, &alice, today).await;

    for (load, reps, rpe) in [
        (0, 5, 87),
        (0, 5, 55),
        (0, 5, 105),
        (0, 5, -80),
        (-2_500, 5, 0),
        (0, -2, 0),
        (0, 1_000, 0),
    ] {
        let response = save_set(&client, set, load, reps, rpe).await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{load} {reps} {rpe}: {}",
            response.body
        );
    }
    assert_eq!(log(&app, &alice, today).await, before);
}

#[tokio::test]
async fn mini_sets_and_partial_reps_beyond_what_a_set_records_are_refused() {
    let app = TestApp::new().await;
    let alice = app.load("set-types-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let before = log(&app, &alice, today).await;
    let myo_rep = before.exercises[1].sets[0].id;

    for draft in [
        Draft {
            partial_reps: -2,
            ..Draft::EMPTY
        },
        Draft {
            partial_reps: 1_000,
            ..Draft::EMPTY
        },
        Draft {
            mini_sets: &[4, -2],
            ..Draft::EMPTY
        },
        Draft {
            mini_set: 1_000,
            ..Draft::EMPTY
        },
        Draft {
            mini_sets: &THIRTEEN_MINI_SETS,
            ..Draft::EMPTY
        },
    ] {
        let response = save_draft(&client, myo_rep, &draft).await;
        assert_eq!(
            response.status,
            StatusCode::BAD_REQUEST,
            "{}",
            response.body
        );
    }
    assert_eq!(log(&app, &alice, today).await, before);
}

#[tokio::test]
async fn a_myo_rep_set_saves_its_mini_sets_and_the_one_being_typed() {
    let app = TestApp::new().await;
    let alice = app.load("set-types-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let myo_rep = log(&app, &alice, today).await.exercises[1].sets[0].id;
    let draft = Draft {
        load: 60_000,
        reps: 14,
        rpe: 90,
        partial_reps: 2,
        mini_sets: &[5, 4],
        mini_set: 4,
    };

    let response = save_draft(&client, myo_rep, &draft).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let saved = log(&app, &alice, today).await.exercises[1].sets[0]
        .done
        .clone();
    assert_eq!(saved.mini_sets, [5, 4, 4]);
    assert_eq!(saved.partial_reps, None);
    let page = client.get(&session_path(today)).await;
    assert!(
        box_labels(&page).contains(&"Set 1, Myo-rep: 60 kg × 14 @9 + 5, 4, 4".to_owned()),
        "{:?}",
        box_labels(&page)
    );
    assert!(page.body.contains("@9 +5,4,4"), "{}", page.body);
}

#[tokio::test]
async fn a_to_failure_set_saves_its_partial_reps_and_never_an_rpe() {
    let app = TestApp::new().await;
    let alice = app.load("set-types-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let leg_curl = log(&app, &alice, today).await.exercises[2].sets[0].id;
    let draft = Draft {
        load: 40_000,
        reps: 8,
        rpe: 80,
        partial_reps: 3,
        mini_sets: &[4],
        mini_set: -1,
    };

    let response = save_draft(&client, leg_curl, &draft).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let saved = log(&app, &alice, today).await.exercises[2].sets[0]
        .done
        .clone();
    assert_eq!(
        (saved.rpe, saved.partial_reps, saved.mini_sets),
        (None, Some(3), vec![])
    );
    let page = client.get(&session_path(today)).await;
    assert!(
        box_labels(&page).contains(&"Set 1, To Failure: 40 kg × 8 + 3 partial reps".to_owned()),
        "{:?}",
        box_labels(&page)
    );
    assert!(page.body.contains("+3p ≈51"), "{}", page.body);
}

#[tokio::test]
async fn filled_in_sets_show_their_e1rm_and_backoffs_their_suggested_load() {
    let app = TestApp::new().await;
    let alice = app.load("set-types-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let top_set = log(&app, &alice, today).await.exercises[0].sets[0].id;

    let page = client.get(&session_path(today)).await;

    assert_eq!(
        box_labels(&page)[..4],
        [
            "Set 1: 150 kg × 3 @9",
            "Set 2, Backoff: empty",
            "Set 3, Backoff: empty",
            "Set 4, Backoff: empty",
        ]
    );
    assert!(page.body.contains("@9 ≈172"), "{}", page.body);
    assert!(page.body.contains("Backoff 4–6 @8 · 85%"), "{}", page.body);
    let hint = "Suggested 146.25 kg (85% of ≈172)";
    assert!(page.body.contains(hint), "{}", page.body);

    save_set(&client, top_set, 140_000, 3, 90).await;
    let changed = overview(&client, today).await;
    assert!(
        changed.body.contains("Suggested 136.25 kg (85% of ≈161)"),
        "{}",
        changed.body
    );

    save_set(&client, top_set, 140_000, 10, 90).await;
    let outside_the_chart = overview(&client, today).await;
    assert!(
        !outside_the_chart.body.contains("Suggested"),
        "{}",
        outside_the_chart.body
    );
}

#[tokio::test]
async fn changing_a_sets_type_keeps_its_values_and_hands_back_its_draft() {
    let app = TestApp::new().await;
    let alice = app.load("set-types-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let backoff = log(&app, &alice, today).await.exercises[0].sets[1].id;
    save_set(&client, backoff, 145_000, 5, 80).await;

    let response = change_type(&client, backoff, "3").await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(
        response.body.contains(r#""target":"4–6""#),
        "{}",
        response.body
    );
    let changed = log(&app, &alice, today).await.exercises[0].sets[1].clone();
    assert_eq!(changed.targets.set_type(), SetType::ToFailure);
    assert_eq!(
        (changed.done.load.map(Kg::grams), changed.done.reps),
        (Some(145_000), Some(5))
    );
    assert_eq!(changed.done.rpe, None);

    let before = log(&app, &alice, today).await;
    for code in ["4", "-1", "Backoff", ""] {
        let refused = change_type(&client, backoff, code).await;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{code}");
    }
    assert_eq!(log(&app, &alice, today).await, before);
}

#[tokio::test]
async fn adding_a_set_adds_an_empty_box() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let bench = log(&app, &alice, today).await.exercises[1].id;

    let response = add_set(&client, bench.get()).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(log(&app, &alice, today).await.exercises[1].sets.len(), 2);
}

#[tokio::test]
async fn start_then_finish_drops_the_empty_sets() {
    let app = TestApp::new().await;
    let alice = app.load("exercises", "alice").await;
    let client = logged_in(&app, &alice).await;
    let created = client.post_form("/sessions", &[]).await;
    let path = created.location.unwrap();
    let squat = exercise_id(&alice, "Squat");
    client
        .post_form(&format!("{path}/exercises/new"), &[("exercise", &squat)])
        .await;
    let id = SessionId::new(path.rsplit('/').next().unwrap().parse().unwrap());

    let refused = client.post_form(&format!("{path}/finish"), &[]).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);

    let started = client.post_form(&format!("{path}/start"), &[]).await;
    assert_eq!(started.location.as_deref(), Some(path.as_str()));
    let page = client.get(&path).await;
    assert_eq!(
        page.text("main p").as_deref(),
        Some("Started 22:00 · 0/1 sets")
    );
    let first = set_ids(&app, &alice, id).await[0];
    let exercise = log(&app, &alice, id).await.exercises[0].id;
    add_set(&client, exercise.get()).await;
    save_set(&client, first, 100_000, 5, 80).await;

    let finished = follow(
        &client,
        client.post_form(&format!("{path}/finish"), &[]).await,
    )
    .await;

    assert_eq!(
        finished.text("main p").as_deref(),
        Some("Finished Mon 5 Jan · 22:00–22:00 · 0:00 · 1 sets")
    );
    assert_eq!(box_labels(&finished), ["Set 1: 100 kg × 5 @8"]);
    assert!(!has(&finished, r#"form[action$="/finish"]"#));
    assert_eq!(
        client.get("/").await.status,
        StatusCode::OK,
        "Today no longer redirects"
    );
}

#[tokio::test]
async fn a_left_open_session_offers_to_finish_at_its_last_set() {
    let app = TestApp::new().await;
    let alice = app.load("session-left-open", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let path = session_path(today);

    let page = client.get(&path).await;
    assert_eq!(
        one_line(&page, r#"[role="status"]"#).as_deref(),
        Some("This Session looks left open. Its last set was at 17:00. Finish at 17:00")
    );

    let finished = follow(
        &client,
        client
            .post_form(&format!("{path}/finish-at-last-set"), &[])
            .await,
    )
    .await;

    assert_eq!(
        finished.text("main p").as_deref(),
        Some("Finished Mon 5 Jan · 16:00–17:00 · 1:00 · 2 sets")
    );
}

#[tokio::test]
async fn a_session_still_going_isnt_left_open() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = session_path(session(&alice, "today"));

    assert!(!has(&client.get(&path).await, r#"[role="status"]"#));
    let refused = client
        .post_form(&format!("{path}/finish-at-last-set"), &[])
        .await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn every_other_page_shows_the_unfinished_session_bar_and_a_dot_on_today() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = session_path(session(&alice, "today"));

    for page in ["/workouts", "/sessions", "/progress", "/account"] {
        let response = client.get(page).await;
        let bar = response
            .html()
            .select(&select(r#"a[aria-label="Resume Ad hoc Session"]"#))
            .next()
            .map(|bar| {
                (
                    bar.attr("href").unwrap_or_default().to_owned(),
                    bar.text()
                        .flat_map(str::split_whitespace)
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            });
        assert_eq!(
            bar,
            Some((
                path.clone(),
                "Ad hoc Session · 0:30 · 1/3 sets Resume".to_owned()
            )),
            "{page}"
        );
        assert!(response.body.contains(", unfinished Session"), "{page}");
    }
}

#[tokio::test]
async fn edit_mode_moves_and_removes_session_exercises() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let path = session_path(today);
    let exercises = log(&app, &alice, today).await.exercises;
    let (squat, bench) = (exercises[0].id.get(), exercises[1].id.get());

    let editing = client.get(&format!("{path}?edit=true")).await;
    let rows: Vec<String> = editing
        .html()
        .select(&select("main li"))
        .map(|row| {
            row.text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(rows, ["Squat 1/2 sets", "Bench Press 0/1 sets"]);

    let moved = client
        .post_form(
            &format!("{path}/exercises/{bench}/shift"),
            &[("direction", "up")],
        )
        .await;
    assert_eq!(
        moved.location,
        Some(format!("{path}?edit=true#exercise-{bench}"))
    );
    let names: Vec<String> = log(&app, &alice, today)
        .await
        .exercises
        .into_iter()
        .map(|found| found.name)
        .collect();
    assert_eq!(names, ["Bench Press", "Squat"]);

    let removed = client
        .post_form(&format!("{path}/exercises/{squat}/remove"), &[])
        .await;
    assert_eq!(removed.location, Some(format!("{path}?edit=true")));
    let names: Vec<String> = log(&app, &alice, today)
        .await
        .exercises
        .into_iter()
        .map(|found| found.name)
        .collect();
    assert_eq!(names, ["Bench Press"]);
}

#[tokio::test]
async fn swapping_keeps_the_sets() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let path = session_path(today);
    let squat = log(&app, &alice, today).await.exercises[0].id.get();
    let pull_up = exercise_id(&alice, "Pull-Up");

    let page = client.get(&format!("{path}/exercises/{squat}/swap")).await;
    assert_eq!(page.status, StatusCode::OK);
    let swapped = client
        .post_form(
            &format!("{path}/exercises/{squat}/swap"),
            &[("exercise", &pull_up)],
        )
        .await;

    assert_eq!(swapped.location, Some(path));
    let first = &log(&app, &alice, today).await.exercises[0];
    assert_eq!(first.name, "Pull-Up");
    assert_eq!(first.sets.len(), 2);
}

#[tokio::test]
async fn another_users_session_is_not_found_and_unchanged() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let bob = app.load("session-in-progress", "bob").await;
    let client = logged_in(&app, &bob).await;
    let today = session(&alice, "today");
    let path = session_path(today);
    let before = log(&app, &alice, today).await;
    let set = before.exercises[0].sets[1].id;
    let exercise = before.exercises[0].id.get();
    let bobs_squat = exercise_id(&bob, "Squat");

    for page in [
        path.clone(),
        format!("{path}/exercises/new"),
        format!("{path}/exercises/{exercise}/swap"),
    ] {
        assert_eq!(
            client.get(&page).await.status,
            StatusCode::NOT_FOUND,
            "{page}"
        );
    }
    for (write, fields) in [
        (format!("{path}/start"), vec![]),
        (format!("{path}/finish"), vec![]),
        (format!("{path}/finish-at-last-set"), vec![]),
        (
            format!("{path}/exercises/new"),
            vec![("exercise", bobs_squat.as_str())],
        ),
        (
            format!("{path}/exercises/{exercise}/swap"),
            vec![("exercise", bobs_squat.as_str())],
        ),
        (
            format!("{path}/exercises/{exercise}/shift"),
            vec![("direction", "down")],
        ),
        (format!("{path}/exercises/{exercise}/remove"), vec![]),
    ] {
        let response = client.post_form(&write, &fields).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{write}");
    }
    for response in [
        save_set(&client, set, 100_000, 5, 80).await,
        change_type(&client, set, "1").await,
        add_set(&client, exercise).await,
        overview(&client, today).await,
    ] {
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{}", response.body);
    }
    assert_eq!(log(&app, &alice, today).await, before);
}
