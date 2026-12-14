#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use domain::{
    account::Email,
    invite::InviteCode,
    model::{LocalDateTime, SessionId, SetType, WorkoutId},
    session::{self, Status},
    workout::NextUp,
};
use fixtures::{
    ALL, Error, ExerciseState, Fixture, NOW, PASSWORD, PASSWORD_HASH, SessionState,
    UTC_OFFSET_MINUTES,
};
use tempfile::TempDir;

async fn database() -> (TempDir, db::Pool) {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("fixtures.db"), db::IfMissing::Create)
        .await
        .unwrap();
    db::migrate(&pool).await.unwrap();
    (dir, pool)
}

#[tokio::test]
async fn every_named_fixture_loads_for_several_users_in_one_database() {
    let (_dir, pool) = database().await;

    for named in ALL {
        for user in ["alice", "bob"] {
            let name = format!("{}-{user}", named.name);
            let handle = (named.build)(NOW, &name).load(&pool).await.unwrap();
            assert_eq!(handle.user.name, name);
        }
    }
}

#[tokio::test]
async fn a_user_can_log_in_with_the_handles_credentials() {
    let (_dir, pool) = database().await;

    let handle = Fixture::at(NOW).user("alice").load(&pool).await.unwrap();

    assert_eq!(handle.user.email, "alice@example.test");
    assert_eq!(handle.user.password, PASSWORD);
    let credentials = db::users::credentials(&pool, &Email::parse("alice@example.test").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(credentials.user, handle.user_id());
    assert_eq!(credentials.password_hash, PASSWORD_HASH);
}

#[tokio::test]
async fn the_invites_fixture_has_one_invite_in_each_state() {
    let (_dir, pool) = database().await;

    let handle = (fixtures::find("invites").unwrap().build)(NOW, "alice")
        .load(&pool)
        .await
        .unwrap();

    let mut tx = db::write_tx(&pool).await.unwrap();
    for (label, usable) in [("unused", true), ("used", false), ("expired", false)] {
        let code = InviteCode::parse(&handle.invites[label]).unwrap();
        let found = db::invites::find_usable(&mut tx, &code.hash(), NOW)
            .await
            .unwrap();
        assert_eq!(found.is_some(), usable, "{label}");
    }
}

#[tokio::test]
async fn the_exercises_fixture_lists_active_and_archived_exercises_by_name() {
    let (_dir, pool) = database().await;

    let handle = (fixtures::find("exercises").unwrap().build)(NOW, "alice")
        .load(&pool)
        .await
        .unwrap();

    let user = handle.user_id();
    let active = db::exercises::active(&pool, user).await.unwrap();
    let archived = db::exercises::archived(&pool, user).await.unwrap();
    assert_eq!(active.len(), 3);
    assert_eq!(archived.len(), 1);
    for exercise in active.iter().chain(&archived) {
        assert_eq!(handle.exercises[&exercise.name], exercise.id.get());
    }
}

#[tokio::test]
async fn the_workouts_fixture_plans_every_set_type() {
    let (_dir, pool) = database().await;

    let handle = (fixtures::find("workouts").unwrap().build)(NOW, "alice")
        .load(&pool)
        .await
        .unwrap();

    let mut planned = Vec::new();
    for id in handle.workouts.values() {
        let plan = db::workouts::plan(&pool, handle.user_id(), WorkoutId::new(*id))
            .await
            .unwrap()
            .unwrap();
        assert!(plan.workout.next.is_some(), "{}", plan.workout.name);
        for exercise in plan.exercises {
            planned.extend(exercise.sets.iter().map(|set| set.targets.set_type()));
        }
    }
    for set_type in SetType::ALL {
        assert!(planned.contains(&set_type), "{set_type:?}");
    }
}

#[tokio::test]
async fn workouts_can_only_refer_to_what_the_fixture_has() {
    let (_dir, pool) = database().await;
    let unknown_exercise =
        Fixture::at(NOW)
            .user("alice")
            .workout("Day 1", None, vec![("Squat", Vec::new())]);
    let unknown_next = Fixture::at(NOW)
        .user("alice")
        .workout("Day 1", Some("Day 2"), Vec::new());
    let repeated = Fixture::at(NOW)
        .user("alice")
        .workout("Day 1", None, Vec::new())
        .workout("day 1", None, Vec::new());

    assert!(
        matches!(unknown_exercise.load(&pool).await, Err(Error::Missing(name)) if name == "Squat")
    );
    assert!(matches!(unknown_next.load(&pool).await, Err(Error::Missing(name)) if name == "Day 2"));
    assert!(
        matches!(repeated.load(&pool).await, Err(Error::InvalidWorkoutName(name)) if name == "day 1")
    );
}

#[tokio::test]
async fn exercise_names_that_are_blank_or_repeated_are_refused() {
    let (_dir, pool) = database().await;

    for names in [["Squat", " "], ["Squat", "squat"]] {
        let fixture = names
            .into_iter()
            .fold(Fixture::at(NOW).user("alice"), |fixture, name| {
                fixture.exercise(name, None, ExerciseState::Active)
            });

        let result = fixture.load(&pool).await;

        assert!(
            matches!(result, Err(Error::InvalidExerciseName(_))),
            "{names:?}"
        );
    }
}

#[tokio::test]
async fn the_expired_invite_was_valid_until_yesterday() {
    let (_dir, pool) = database().await;
    let handle = (fixtures::find("invites").unwrap().build)(NOW, "alice")
        .load(&pool)
        .await
        .unwrap();
    let code = InviteCode::parse(&handle.invites["expired"]).unwrap();
    let two_days_ago = domain::clock::before(NOW, std::time::Duration::from_hours(48));

    let mut tx = db::write_tx(&pool).await.unwrap();
    let found = db::invites::find_usable(&mut tx, &code.hash(), two_days_ago)
        .await
        .unwrap();

    assert!(found.is_some());
}

#[tokio::test]
async fn an_unused_invite_is_usable_now_and_different_each_time() {
    let (_dir, pool) = database().await;

    let first = fixtures::unused_invite(&pool, NOW).await.unwrap();
    let second = fixtures::unused_invite(&pool, NOW).await.unwrap();

    assert_ne!(first.as_str(), second.as_str());
    for code in [first, second] {
        assert!(
            db::invites::is_usable(&pool, &code.hash(), NOW)
                .await
                .unwrap()
        );
    }
}

#[tokio::test]
async fn an_unused_invite_can_share_a_database_with_every_named_fixture() {
    for named in ALL {
        let (_dir, pool) = database().await;
        (named.build)(NOW, "dev").load(&pool).await.unwrap();

        let code = fixtures::unused_invite(&pool, NOW).await.unwrap();

        assert!(
            db::invites::is_usable(&pool, &code.hash(), NOW)
                .await
                .unwrap(),
            "{}",
            named.name
        );
    }
}

#[tokio::test]
async fn the_handle_prints_as_json() {
    let (_dir, pool) = database().await;

    let handle = Fixture::at(NOW).user("alice").load(&pool).await.unwrap();

    assert_eq!(
        serde_json::to_string(&handle).unwrap(),
        format!(
            r#"{{"user":{{"id":{},"name":"alice","email":"alice@example.test","password":"fixture-password"}}}}"#,
            handle.user.id
        )
    );
}

#[tokio::test]
async fn a_user_name_is_loaded_only_once_per_database() {
    let (_dir, pool) = database().await;
    Fixture::at(NOW).user("alice").load(&pool).await.unwrap();

    let again = Fixture::at(NOW).user("Alice").load(&pool).await;

    assert!(matches!(again, Err(Error::UserExists(name)) if name == "Alice"));
}

#[tokio::test]
async fn names_that_dont_make_an_email_are_refused() {
    let (_dir, pool) = database().await;

    for name in ["", "a b", "a@b"] {
        let result = Fixture::at(NOW).user(name).load(&pool).await;

        assert!(matches!(result, Err(Error::InvalidUserName(_))), "{name:?}");
    }
}

#[tokio::test]
async fn a_fixture_without_a_user_is_refused() {
    let (_dir, pool) = database().await;

    let result = Fixture::at(NOW).load(&pool).await;

    assert!(matches!(result, Err(Error::NoUser)));
}

#[test]
fn fixture_names_are_unique() {
    let mut names: Vec<&str> = ALL.iter().map(|named| named.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ALL.len());
}

async fn load_named(pool: &db::Pool, name: &str) -> fixtures::Handle {
    (fixtures::find(name).unwrap().build)(NOW, "alice")
        .load(pool)
        .await
        .unwrap()
}

fn local_minutes_ago(minutes: i64) -> LocalDateTime {
    let local_now = NOW.unix_millis() + UTC_OFFSET_MINUTES * 60_000;
    LocalDateTime::from_millis(local_now - minutes * 60_000)
}

#[tokio::test]
async fn the_session_in_progress_fixture_has_a_finished_session_and_an_unfinished_one() {
    let (_dir, pool) = database().await;

    let handle = load_named(&pool, "session-in-progress").await;

    let user = handle.user_id();
    let unfinished = db::sessions::unfinished(&pool, user)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unfinished.session.id.get(), handle.sessions["today"]);
    assert_eq!(
        unfinished.session.status,
        Status::InProgress {
            started: local_minutes_ago(30)
        }
    );
    assert_eq!((unfinished.filled_in, unfinished.sets), (1, 3));
    assert_eq!(unfinished.last_logged, Some(local_minutes_ago(20)));
    let log = db::sessions::log(&pool, user, unfinished.session.id)
        .await
        .unwrap()
        .unwrap();
    let names: Vec<_> = log
        .exercises
        .iter()
        .map(|found| found.name.as_str())
        .collect();
    assert_eq!(names, ["Squat", "Bench Press"]);
    let finished = db::sessions::last_finished(&pool, user)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(finished.session.id.get(), handle.sessions["yesterday"]);
    assert_eq!((finished.filled_in, finished.sets), (2, 2));
}

#[tokio::test]
async fn the_left_open_fixture_is_left_open() {
    let (_dir, pool) = database().await;

    let handle = load_named(&pool, "session-left-open").await;

    let unfinished = db::sessions::unfinished(&pool, handle.user_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        session::left_open(&unfinished, local_minutes_ago(0)),
        Some(local_minutes_ago(5 * 60))
    );
}

#[tokio::test]
async fn a_second_unfinished_session_is_refused() {
    let (_dir, pool) = database().await;

    let result = Fixture::at(NOW)
        .user("alice")
        .session("one", SessionState::NotStarted, vec![])
        .session("two", SessionState::NotStarted, vec![])
        .load(&pool)
        .await;

    assert!(matches!(result, Err(Error::SecondUnfinished(label)) if label == "two"));
}

#[tokio::test]
async fn the_session_history_fixture_spans_last_month() {
    let (_dir, pool) = database().await;

    let handle = load_named(&pool, "session-history").await;

    let listed = db::sessions::list(&pool, handle.user_id()).await.unwrap();
    let ids: Vec<i64> = listed.iter().map(|found| found.session.id.get()).collect();
    assert_eq!(
        ids,
        ["today", "yesterday", "last-month"].map(|label| handle.sessions[label])
    );
    let last_month = &listed[2];
    assert_eq!(
        last_month.session.status,
        Status::Finished {
            started: local_minutes_ago(10 * 24 * 60 + 90),
            ended: local_minutes_ago(10 * 24 * 60 + 30),
        }
    );
    assert_eq!((last_month.filled_in, last_month.sets), (3, 3));
    let Status::Finished { started, .. } = last_month.session.status else {
        panic!("finished")
    };
    assert_eq!(session::month(started), "December 2025");
}

#[tokio::test]
async fn the_logging_with_history_fixture_has_last_time_through_the_plan() {
    let (_dir, pool) = database().await;

    let handle = load_named(&pool, "logging-with-history").await;

    let user = handle.user_id();
    let today = SessionId::new(handle.sessions["today"]);
    let log = db::sessions::log(&pool, user, today)
        .await
        .unwrap()
        .unwrap();
    let names: Vec<&str> = log
        .exercises
        .iter()
        .map(|found| found.name.as_str())
        .collect();
    assert_eq!(names, ["Squat", "Lat Pulldown", "Deadlift"]);
    let mut last_times = Vec::new();
    for exercise in &log.exercises {
        let found = db::history::last_time(&pool, user, exercise.id)
            .await
            .unwrap();
        last_times.push(found.map(|found| (found.started, found.sets.len())));
    }
    let three_days_ago = Some(local_minutes_ago(3 * 24 * 60 + 70));
    assert_eq!(
        last_times,
        [
            three_days_ago.map(|at| (at, 4)),
            three_days_ago.map(|at| (at, 1)),
            None,
        ]
    );
    let lat_pulldown = db::history::last_time(&pool, user, log.exercises[1].id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(lat_pulldown.sets[0].done.mini_sets, [5, 4, 4]);
}

#[tokio::test]
async fn the_next_up_fixture_follows_powerlifting_day_1_and_the_ad_hoc_one_doesnt() {
    let (_dir, pool) = database().await;

    let next = load_named(&pool, "next-up").await;
    let after = (fixtures::find("after-ad-hoc").unwrap().build)(NOW, "bob")
        .load(&pool)
        .await
        .unwrap();

    let last = SessionId::new(next.sessions["last"]);
    let log = db::sessions::log(&pool, next.user_id(), last)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(log.session.name, "Powerlifting Day 1");
    let sets: Vec<(usize, usize)> = log
        .exercises
        .iter()
        .map(|exercise| {
            let extra = exercise.sets.iter().filter(|set| set.is_extra).count();
            (exercise.sets.len(), extra)
        })
        .collect();
    assert_eq!(sets, [(5, 0), (3, 0), (1, 0)]);
    let day_2 = WorkoutId::new(next.workouts["Powerlifting Day 2"]);
    assert_eq!(
        db::workouts::next_up(&pool, next.user_id()).await.unwrap(),
        NextUp::Workout {
            id: day_2,
            after: "Powerlifting Day 1".to_owned()
        }
    );
    assert_eq!(
        db::workouts::next_up(&pool, after.user_id()).await.unwrap(),
        NextUp::AfterAdHoc
    );
}
