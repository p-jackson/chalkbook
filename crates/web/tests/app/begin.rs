use topcoat::router::StatusCode;

use crate::{
    sessions::logged_in,
    support::{TestClient, TestResponse, select},
};

const DAY_1: &str = "Powerlifting Day 1";
const DAY_2: &str = "Powerlifting Day 2";
const SECTION_TITLES: &str = "main section:not([aria-labelledby]) > div > h2";

fn workout_path(handle: &fixtures::Handle, name: &str) -> String {
    let id = handle.workouts.get(name);
    format!("/workouts/{}", id.unwrap())
}

fn one_line(text: impl Iterator<Item = impl AsRef<str>>) -> String {
    let text: String = text.map(|part| part.as_ref().to_owned()).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn texts(response: &TestResponse, selector: &str) -> Vec<String> {
    let html = response.html();
    html.select(&select(selector))
        .map(|found| one_line(found.text()))
        .collect()
}

fn attrs(response: &TestResponse, selector: &str, name: &str) -> Vec<String> {
    let html = response.html();
    html.select(&select(selector))
        .filter_map(|found| found.attr(name).map(str::to_owned))
        .collect()
}

fn next_up(response: &TestResponse) -> Option<(String, Vec<String>, String)> {
    let html = response.html();
    let card = html
        .select(&select("section[aria-labelledby=next-up-name]"))
        .next()?;
    let name = one_line(card.select(&select("h2")).next()?.text());
    let plan = card
        .select(&select("dl > div"))
        .map(|line| one_line(line.text()))
        .collect();
    let begin = card.select(&select("form")).next()?.attr("action")?;
    Some((name, plan, begin.to_owned()))
}

fn begin_buttons(response: &TestResponse) -> Vec<(String, String)> {
    let html = response.html();
    html.select(&select("main button[formaction]"))
        .map(|button| {
            let action = button.attr("formaction").unwrap_or_default().to_owned();
            (one_line(button.text()), action)
        })
        .collect()
}

fn begin_button_disabled(response: &TestResponse) -> Option<bool> {
    let html = response.html();
    let button = html
        .select(&select("main form[action$='/begin'] button"))
        .next()?;
    Some(button.attr("disabled").is_some())
}

fn rows(response: &TestResponse) -> Vec<String> {
    texts(response, "main li")
}

async fn begin(client: &TestClient<'_>, workout: &str) -> TestResponse {
    client.post_form(&format!("{workout}/begin"), &[]).await
}

async fn follow(client: &TestClient<'_>, response: TestResponse) -> TestResponse {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    client.get(&response.location.unwrap()).await
}

#[tokio::test]
async fn today_suggests_the_next_workout_with_its_plan_then_the_others() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("next-up", "alice").await;
    let client = logged_in(&app, &alice).await;

    let today = client.get("/").await;

    assert_eq!(today.status, StatusCode::OK);
    assert_eq!(
        next_up(&today),
        Some((
            DAY_2.to_owned(),
            vec![
                "Deadlift 2–4 @8, 2 × Backoff 4–6 @8 · 85%".to_owned(),
                "Leg Curl 2 × To Failure 10–15".to_owned(),
            ],
            format!("{}/begin", workout_path(&alice, DAY_2)),
        ))
    );
    assert!(today.body.contains(&format!("After {DAY_1}")));
    assert_eq!(texts(&today, SECTION_TITLES), ["Or begin", "Last Session"]);
    assert_eq!(
        begin_buttons(&today),
        [
            (
                "Arms".to_owned(),
                format!("{}/begin", workout_path(&alice, "Arms"))
            ),
            (
                DAY_1.to_owned(),
                format!("{}/begin", workout_path(&alice, DAY_1))
            ),
        ]
    );
    assert_eq!(
        attrs(&today, "main form[action='/sessions']", "method"),
        ["post"]
    );
    assert!(rows(&today).last().unwrap().starts_with(DAY_1));
}

#[tokio::test]
async fn after_an_ad_hoc_session_today_says_nothing_is_next_up_and_lists_every_workout() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("after-ad-hoc", "alice").await;
    let client = logged_in(&app, &alice).await;

    let today = client.get("/").await;

    assert_eq!(next_up(&today), None);
    assert!(
        today
            .body
            .contains("Your last Session was ad hoc, so nothing is next up.")
    );
    assert_eq!(
        texts(&today, SECTION_TITLES),
        ["Begin a Workout", "Last Session"]
    );
    let names: Vec<String> = begin_buttons(&today)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["Arms", DAY_1, DAY_2]);
}

#[tokio::test]
async fn before_any_session_today_lists_the_workouts_without_a_suggestion() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("workouts", "alice").await;
    let client = logged_in(&app, &alice).await;

    let today = client.get("/").await;

    assert_eq!(next_up(&today), None);
    assert!(!today.body.contains("nothing is next up"));
    assert_eq!(begin_buttons(&today).len(), 3);
}

#[tokio::test]
async fn begin_makes_a_not_started_session_with_extra_sets_from_last_time() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("next-up", "alice").await;
    let client = logged_in(&app, &alice).await;

    let begun = begin(&client, &workout_path(&alice, DAY_1)).await;
    let location = begun.location.clone();
    let session = follow(&client, begun).await;

    assert!(location.as_deref().unwrap().starts_with("/sessions/"));
    assert_eq!(texts(&session, "h1"), [DAY_1]);
    assert!(session.body.contains("Not started · 0/9 sets"));
    let boxes = attrs(
        &session,
        "main section button[aria-label^='Set ']",
        "aria-label",
    );
    assert_eq!(
        boxes,
        [
            "Set 1: empty",
            "Set 2, Backoff: empty",
            "Set 3, Backoff: empty",
            "Set 4, Backoff: empty",
            "Set 5, Extra, Backoff: empty",
            "Set 1: empty",
            "Set 2: empty",
            "Set 3: empty",
            "Set 1, Myo-rep: empty",
        ]
    );
    assert_eq!(client.get("/").await.location, location);
}

#[tokio::test]
async fn begin_is_disabled_while_a_session_is_unfinished_and_goes_to_that_one() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("next-up", "alice").await;
    let client = logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    assert_eq!(
        begin_button_disabled(&client.get(&day_1).await),
        Some(false)
    );
    let unfinished = begin(&client, &workout_path(&alice, DAY_2)).await;

    let page = client.get(&day_1).await;
    let again = begin(&client, &day_1).await;

    assert_eq!(begin_button_disabled(&page), Some(true));
    assert!(page.body.contains("Finish your unfinished Session first"));
    assert_eq!(again.location, unfinished.location);
    let today = client.get("/").await;
    assert_eq!(today.location, unfinished.location);
}

#[tokio::test]
async fn a_followed_workout_is_archived_instead_of_deleted_and_can_be_unarchived() {
    let app = crate::support::TestApp::new().await;
    let alice = app.load("next-up", "alice").await;
    let client = logged_in(&app, &alice).await;
    let day_1 = workout_path(&alice, DAY_1);
    let archive = format!("{day_1}/archive");

    let page = client.get(&day_1).await;
    assert!(rows(&page).contains(&"Archive Workout".to_owned()));
    assert!(!rows(&page).contains(&"Delete Workout".to_owned()));
    for response in [
        client.get(&format!("{day_1}/delete")).await,
        client.post_form(&format!("{day_1}/delete"), &[]).await,
    ] {
        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.location.as_deref(), Some(archive.as_str()));
    }
    let asked = client.get(&archive).await;
    assert!(asked.body.contains(&format!(
        "It will no longer be the next Workout after \u{201c}{DAY_2}\u{201d}."
    )));

    let archived = client.post_form(&archive, &[]).await;

    assert_eq!(archived.location.as_deref(), Some("/workouts"));
    let list = client.get("/workouts").await;
    assert_eq!(texts(&list, SECTION_TITLES), ["Archived"]);
    assert_eq!(rows(&list), ["New Workout", "Arms Repeats", DAY_2, DAY_1]);
    assert!(
        rows(&client.get(&workout_path(&alice, DAY_2)).await)
            .contains(&"Next Workout None".to_owned())
    );
    let page = client.get(&day_1).await;
    assert!(page.body.contains("is archived"));
    assert_eq!(begin_button_disabled(&page), None);
    assert_eq!(begin(&client, &day_1).await.status, StatusCode::NOT_FOUND);
    let next = client
        .get(&format!("{}/next", workout_path(&alice, DAY_2)))
        .await;
    assert!(!texts(&next, "main li").contains(&DAY_1.to_owned()));
    let today = client.get("/").await;
    assert_eq!(
        next_up(&today).map(|(name, ..)| name),
        Some(DAY_2.to_owned())
    );
    assert_eq!(begin_buttons(&today).len(), 1);

    let unarchived = client.post_form(&format!("{day_1}/unarchive"), &[]).await;

    assert_eq!(unarchived.location.as_deref(), Some(day_1.as_str()));
    assert_eq!(
        rows(&client.get("/workouts").await),
        [
            "New Workout",
            "Arms Repeats",
            &format!("{DAY_1} Next: {DAY_2}"),
            DAY_2
        ]
    );
    assert_eq!(
        begin_button_disabled(&client.get(&day_1).await),
        Some(false)
    );
}
