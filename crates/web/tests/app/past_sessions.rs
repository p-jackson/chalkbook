use domain::{model::LocalDateTime, session};
use topcoat::router::StatusCode;

use crate::{
    admin::{chalkbook, stderr},
    sessions::{
        box_labels, follow, has, log, logged_in, one_line, save_set, session, session_path, set_ids,
    },
    support::{TestApp, TestResponse, field_error, select},
};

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

fn local(text: &str) -> LocalDateTime {
    session::parse_datetime_input(text).unwrap()
}

#[tokio::test]
async fn the_sessions_tab_lists_them_by_month_with_the_unfinished_one_first() {
    let app = TestApp::new().await;
    let alice = app.load("session-history", "alice").await;
    let client = logged_in(&app, &alice).await;

    let response = client.get("/sessions").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        texts(&response, "main section h2"),
        ["Unfinished", "January 2026", "December 2025"]
    );
    assert_eq!(
        texts(&response, "main li"),
        [
            "Ad hoc Session 0:30 · 1/3 sets",
            "Ad hoc Session Sun 4 Jan · 21:00–21:45, 2 sets",
            "Ad hoc Session Fri 26 Dec · 20:30–21:30, 3 sets",
        ]
    );
    let hrefs: Vec<String> = response
        .html()
        .select(&select("main li a"))
        .map(|link| link.attr("href").unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        hrefs,
        ["today", "yesterday", "last-month"].map(|label| session_path(session(&alice, label)))
    );
    assert!(!response.body.contains("No Sessions yet"));
}

#[tokio::test]
async fn a_finished_session_shows_its_duration_and_offers_edit_and_delete() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = session_path(session(&alice, "yesterday"));

    let response = client.get(&path).await;

    assert_eq!(
        response.text("main p").as_deref(),
        Some("Finished Sun 4 Jan · 21:00–21:45 · 0:45 · 2 sets")
    );
    assert_eq!(
        box_labels(&response),
        ["Set 1: 100 kg × 5 @8", "Set 2: 100 kg × 5 @8.5"]
    );
    assert!(has(
        &response,
        r#"main button[aria-label^="Set 1"][disabled]"#
    ));
    assert!(has(
        &response,
        &format!(r#"main section a[href="{path}?edit=true"]"#)
    ));
    assert!(has(&response, &format!(r#"main a[href="{path}/delete"]"#)));
    assert!(!has(&response, r#"[role="dialog"]"#), "no set sheet");
    assert!(!has(&response, r#"button[aria-label^="Add a set"]"#));
}

#[tokio::test]
async fn editing_a_finished_session_opens_its_boxes_times_and_set_times() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let sets = set_ids(&app, &alice, yesterday).await;
    let exercise = log(&app, &alice, yesterday).await.exercises[0].id.get();

    let response = client.get(&format!("{path}?edit=true")).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        texts(&response, "main section h2"),
        ["Exercises", "Squat", "When each set was done"]
    );
    assert_eq!(
        texts(&response, "main li"),
        [
            "Times Sun 4 Jan · 21:00–21:45",
            "Squat 2/2 sets",
            "Add exercise",
            "Squat · Set 1 21:10",
            "Squat · Set 2 21:20",
        ]
    );
    assert!(has(&response, &format!(r#"main a[href="{path}/times"]"#)));
    assert!(has(
        &response,
        &format!(r#"main a[href="{path}/sets/{}"]"#, sets[0].get())
    ));
    assert!(has(&response, &format!(r#"main section a[href="{path}"]"#)));
    assert!(has(
        &response,
        &format!(r#"main a[href="{path}/exercises/{exercise}/swap"]"#)
    ));
    assert!(!has(
        &response,
        r#"main button[aria-label^="Set "][disabled]"#
    ));
    assert!(has(&response, r#"button[aria-label="Add a set of Squat"]"#));
    assert!(has(&response, r#"[role="dialog"][hidden]"#));
    assert!(!has(&response, &format!(r#"main a[href="{path}/delete"]"#)));
}

#[tokio::test]
async fn a_finished_sessions_times_change_and_the_end_cant_come_first() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let times = format!("{path}/times");

    let page = client.get(&times).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.text("main h1").as_deref(), Some("Times"));
    assert_eq!(
        page.value("input[name=started]").as_deref(),
        Some("2026-01-04T21:00")
    );
    assert_eq!(
        page.value("input[name=ended]").as_deref(),
        Some("2026-01-04T21:45")
    );
    assert!(has(&page, r#"input[name=ended][type="datetime-local"]"#));

    let backwards = client
        .post_form(
            &times,
            &[
                ("started", "2026-01-04T21:00"),
                ("ended", "2026-01-04T20:59"),
            ],
        )
        .await;
    assert_eq!(backwards.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        field_error(&backwards, "ended").as_deref(),
        Some("The end can\u{2019}t be before the start")
    );
    assert_eq!(field_error(&backwards, "started"), None);
    assert_eq!(
        backwards.value("input[name=ended]").as_deref(),
        Some("2026-01-04T20:59")
    );

    let garbled = client
        .post_form(&times, &[("started", "yesterday"), ("ended", "")])
        .await;
    assert_eq!(garbled.status, StatusCode::UNPROCESSABLE_ENTITY);
    for name in ["started", "ended"] {
        assert_eq!(
            field_error(&garbled, name).as_deref(),
            Some("Enter a date and time"),
            "{name}"
        );
    }

    let saved = client
        .post_form(
            &times,
            &[
                ("started", "2026-01-04T20:30"),
                ("ended", "2026-01-04T21:50"),
            ],
        )
        .await;
    assert_eq!(saved.location, Some(format!("{path}?edit=true")));
    let page = client.get(&path).await;
    assert_eq!(
        page.text("main p").as_deref(),
        Some("Finished Sun 4 Jan · 20:30–21:50 · 1:20 · 2 sets")
    );
}

#[tokio::test]
async fn a_set_can_be_backdated() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let set = set_ids(&app, &alice, yesterday).await[1];
    let set_path = format!("{path}/sets/{}", set.get());

    let page = client.get(&set_path).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.text("main h1").as_deref(), Some("Squat · Set 2"));
    assert_eq!(
        page.value("input[name=logged]").as_deref(),
        Some("2026-01-04T21:20")
    );

    let refused = client.post_form(&set_path, &[("logged", "soon")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        field_error(&refused, "logged").as_deref(),
        Some("Enter a date and time")
    );

    let saved = client
        .post_form(&set_path, &[("logged", "2026-01-03T18:05")])
        .await;
    assert_eq!(saved.location, Some(format!("{path}?edit=true")));
    let sets = &log(&app, &alice, yesterday).await.exercises[0].sets;
    assert_eq!(sets[1].logged, Some(local("2026-01-03T18:05")));
    let editing = client.get(&format!("{path}?edit=true")).await;
    assert!(
        texts(&editing, "main li").contains(&"Squat · Set 2 Sat 3 Jan 18:05".to_owned()),
        "a set on another day shows its day"
    );
}

#[tokio::test]
async fn a_finished_sessions_sets_change_in_the_sheet_and_keep_their_times() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let set = set_ids(&app, &alice, yesterday).await[0];

    let response = save_set(&client, set, 102_500, 4, 90).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let page = client.get(&session_path(yesterday)).await;
    assert_eq!(
        box_labels(&page),
        ["Set 1: 102.5 kg × 4 @9", "Set 2: 100 kg × 5 @8.5"]
    );
    let sets = &log(&app, &alice, yesterday).await.exercises[0].sets;
    assert_eq!(sets[0].logged, Some(local("2026-01-04T21:10")));
}

#[tokio::test]
async fn adding_and_swapping_exercises_in_a_finished_session_return_to_edit_mode() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let squat = log(&app, &alice, yesterday).await.exercises[0].id.get();
    let bench = crate::sessions::exercise_id(&alice, "Bench Press");
    let pull_up = crate::sessions::exercise_id(&alice, "Pull-Up");

    let picker = client.get(&format!("{path}/exercises/new")).await;
    assert!(has(&picker, r#"a[aria-current="page"][href="/sessions"]"#));
    let added = client
        .post_form(&format!("{path}/exercises/new"), &[("exercise", &bench)])
        .await;
    assert_eq!(added.location, Some(format!("{path}?edit=true")));
    let swapped = client
        .post_form(
            &format!("{path}/exercises/{squat}/swap"),
            &[("exercise", &pull_up)],
        )
        .await;
    assert_eq!(swapped.location, Some(format!("{path}?edit=true")));

    let names: Vec<String> = log(&app, &alice, yesterday)
        .await
        .exercises
        .into_iter()
        .map(|found| found.name)
        .collect();
    assert_eq!(names, ["Pull-Up", "Bench Press"]);
}

#[tokio::test]
async fn times_and_backdating_are_only_for_finished_sessions() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    let path = session_path(today);
    let set = set_ids(&app, &alice, today).await[0];
    let set_path = format!("{path}/sets/{}", set.get());

    for page in [format!("{path}/times"), set_path.clone()] {
        assert_eq!(
            client.get(&page).await.status,
            StatusCode::NOT_FOUND,
            "{page}"
        );
    }
    let times = client
        .post_form(
            &format!("{path}/times"),
            &[
                ("started", "2026-01-05T21:00"),
                ("ended", "2026-01-05T21:30"),
            ],
        )
        .await;
    assert_eq!(times.status, StatusCode::NOT_FOUND);
    let backdated = client
        .post_form(&set_path, &[("logged", "2026-01-05T21:00")])
        .await;
    assert_eq!(backdated.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deleting_asks_first_then_the_session_is_gone_from_every_page() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = session_path(session(&alice, "yesterday"));
    assert!(has(&client.get("/").await, "main li"));

    let confirm = client.get(&format!("{path}/delete")).await;
    assert_eq!(confirm.status, StatusCode::OK);
    assert_eq!(confirm.text("main h1").as_deref(), Some("Delete Session?"));
    assert_eq!(
        one_line(&confirm, "main p").as_deref(),
        Some(
            "\u{201c}Ad hoc Session\u{201d} from Sun 4 Jan and its 2 sets will be gone from your history."
        )
    );

    let deleted = client.post_form(&format!("{path}/delete"), &[]).await;

    assert_eq!(deleted.location.as_deref(), Some("/sessions"));
    let list = follow(&client, deleted).await;
    assert_eq!(list.text("main h2").as_deref(), Some("No Sessions yet"));
    assert!(!has(&client.get("/").await, "main li"), "no Last Session");
    assert_eq!(client.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        client
            .post_form(&format!("{path}/delete"), &[])
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn deleting_the_unfinished_session_lets_today_start_another() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let path = session_path(session(&alice, "today"));
    let page = client.get(&path).await;
    assert!(has(&page, &format!(r#"main a[href="{path}/delete"]"#)));
    let confirm = client.get(&format!("{path}/delete")).await;
    assert_eq!(
        one_line(&confirm, "main p").as_deref(),
        Some(
            "\u{201c}Ad hoc Session\u{201d} from Mon 5 Jan and its 1 set will be gone from your history."
        )
    );

    client.post_form(&format!("{path}/delete"), &[]).await;

    assert_eq!(client.get("/").await.status, StatusCode::OK);
    let list = client.get("/sessions").await;
    assert_eq!(texts(&list, "main section h2"), ["January 2026"]);
}

#[tokio::test]
async fn logged_out_requests_to_the_new_pages_are_refused() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let set = set_ids(&app, &alice, yesterday).await[0];
    let set_path = format!("{path}/sets/{}", set.get());
    let before = log(&app, &alice, yesterday).await;
    let logged_out = app.client();

    for page in [
        "/sessions".to_owned(),
        format!("{path}/times"),
        set_path.clone(),
        format!("{path}/delete"),
    ] {
        let response = logged_out.get(&page).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{page}");
        assert!(response.location.unwrap().starts_with("/login"), "{page}");
    }
    for (path, fields) in [
        (
            format!("{path}/times"),
            vec![
                ("started", "2026-01-04T20:00"),
                ("ended", "2026-01-04T22:00"),
            ],
        ),
        (set_path.clone(), vec![("logged", "2026-01-04T20:00")]),
        (format!("{path}/delete"), vec![]),
    ] {
        let response = logged_out.post_form(&path, &fields).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(response.location.as_deref(), Some("/login"), "{path}");
    }
    assert_eq!(log(&app, &alice, yesterday).await, before);
}

#[tokio::test]
async fn another_users_finished_session_cant_be_seen_changed_or_deleted() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let bob = app.load("finished-session", "bob").await;
    let client = logged_in(&app, &bob).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    let set = set_ids(&app, &alice, yesterday).await[0];
    let set_path = format!("{path}/sets/{}", set.get());
    let before = log(&app, &alice, yesterday).await;

    let list = client.get("/sessions").await;
    assert!(!has(&list, &format!(r#"a[href="{path}"]"#)));
    for page in [
        format!("{path}?edit=true"),
        format!("{path}/times"),
        set_path.clone(),
        format!("{path}/delete"),
    ] {
        assert_eq!(
            client.get(&page).await.status,
            StatusCode::NOT_FOUND,
            "{page}"
        );
    }
    for (write, fields) in [
        (
            format!("{path}/times"),
            vec![
                ("started", "2026-01-04T20:00"),
                ("ended", "2026-01-04T22:00"),
            ],
        ),
        (set_path.clone(), vec![("logged", "2026-01-04T20:00")]),
        (format!("{path}/delete"), vec![]),
    ] {
        let response = client.post_form(&write, &fields).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{write}");
    }
    let saved = save_set(&client, set, 1_000, 1, 60).await;
    assert_eq!(saved.status, StatusCode::NOT_FOUND);
    assert_eq!(log(&app, &alice, yesterday).await, before);
}

#[tokio::test]
async fn the_admin_restores_a_deleted_session() {
    let app = TestApp::new().await;
    let alice = app.load("finished-session", "alice").await;
    let client = logged_in(&app, &alice).await;
    let yesterday = session(&alice, "yesterday");
    let path = session_path(yesterday);
    client.post_form(&format!("{path}/delete"), &[]).await;
    let id = yesterday.get().to_string();

    let output = chalkbook(&app, &["session", "restore", &id], "");

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("Restored Session {id} of alice@example.test")
    );
    assert_eq!(client.get(&path).await.status, StatusCode::OK);

    let again = chalkbook(&app, &["session", "restore", &id], "");
    assert!(!again.status.success());
    assert!(
        stderr(&again).contains(&format!(
            "there's no deleted Session {id}: it was never deleted, or was purged"
        )),
        "{}",
        stderr(&again)
    );
}

#[tokio::test]
async fn the_admin_cant_restore_a_second_unfinished_session() {
    let app = TestApp::new().await;
    let alice = app.load("session-in-progress", "alice").await;
    let client = logged_in(&app, &alice).await;
    let today = session(&alice, "today");
    client
        .post_form(&format!("{}/delete", session_path(today)), &[])
        .await;
    let created = client.post_form("/sessions", &[]).await;
    let current = created.location.unwrap();
    let current = current.rsplit('/').next().unwrap();
    let id = today.get().to_string();

    let output = chalkbook(&app, &["session", "restore", &id], "");

    assert!(!output.status.success());
    let error = stderr(&output);
    assert!(
        error.contains(&format!(
            "Session {id} is unfinished, and alice@example.test already has the unfinished Session {current}: they must finish or delete that one first"
        )),
        "{error}"
    );
    assert_eq!(
        client.get(&session_path(today)).await.status,
        StatusCode::NOT_FOUND
    );
}
