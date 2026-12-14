#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::num::NonZeroU8;

use db::{exercises, history, session_exercises, sessions, sets};
use domain::{
    account::Email,
    exercise::ExerciseName,
    history::LastTime,
    model::{
        ExerciseId, Instant, Kg, LocalDateTime, PlannedExerciseId, Rpe, SessionExerciseId,
        SessionId, SetType, UserId,
    },
    planned_set::{RepRange, Targets},
    progress::PastSession,
    session::{AD_HOC_NAME, Done},
    workout::WorkoutName,
};
use sqlx::{AssertSqlSafe, Row as _};
use tempfile::TempDir;

const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);
const DAY: i64 = 24 * 60 * 60 * 1000;

fn day(day: i64) -> LocalDateTime {
    LocalDateTime::from_millis(1_767_650_400_000 + day * DAY)
}

macro_rules! write {
    ($db:expr, $function:path $(, $arg:expr)* $(,)?) => {{
        let mut tx = db::write_tx(&$db.pool).await.unwrap();
        let result = $function(&mut tx $(, $arg)*).await.unwrap();
        tx.commit().await.unwrap();
        result
    }};
}

#[derive(Clone, Copy)]
enum Doing {
    Exercise(ExerciseId),
    Planned(PlannedExerciseId),
}

struct TestDb {
    pool: db::Pool,
    _dir: TempDir,
}

impl TestDb {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = db::connect(&dir.path().join("test.db"), db::IfMissing::Create)
            .await
            .unwrap();
        db::migrate(&pool).await.unwrap();
        Self { pool, _dir: dir }
    }

    async fn user(&self, email: &str) -> UserId {
        let email = Email::parse(email).unwrap();
        let hash = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNoaGFzaA";
        match write!(self, db::users::create, &email, hash, NOW) {
            db::users::NewUser::Created(user) => user,
            db::users::NewUser::EmailTaken => panic!("{email} is taken"),
        }
    }

    async fn exercise(&self, user: UserId, name: &str) -> ExerciseId {
        let name = ExerciseName::parse(name).unwrap();
        match write!(self, exercises::create, user, &name, Kg::from_grams(1_250)) {
            exercises::NewExercise::Created(id) => id,
            exercises::NewExercise::NameTaken(holder) => panic!("taken by {holder:?}"),
        }
    }

    async fn planned(
        &self,
        user: UserId,
        workout: &str,
        exercise: ExerciseId,
    ) -> PlannedExerciseId {
        let name = WorkoutName::parse(workout).unwrap();
        let workout = match write!(self, db::workouts::create, user, &name) {
            db::workouts::NewWorkout::Created(id) => id,
            db::workouts::NewWorkout::NameTaken(holder) => panic!("taken by {holder}"),
        };
        let top_set = Targets::Straight {
            reps: RepRange::new(NonZeroU8::new(3), NonZeroU8::new(5)).unwrap(),
            rpe: Rpe::from_tenths(80),
        };
        let sets = [top_set];
        write!(
            self,
            db::planned_exercises::add,
            user, workout, exercise, &sets
        )
        .unwrap()
    }

    async fn unfinished(
        &self,
        user: UserId,
        exercises: &[(Doing, &[Done])],
        at: LocalDateTime,
    ) -> (SessionId, Vec<SessionExerciseId>) {
        let session = match write!(self, sessions::create, user, NOW) {
            sessions::NewSession::Created(id) => id,
            sessions::NewSession::AlreadyUnfinished(id) => panic!("{id:?} is unfinished"),
        };
        let mut added = Vec::new();
        for (doing, done) in exercises {
            let (session_exercise, mut ids) = match *doing {
                Doing::Exercise(exercise) => {
                    let found = write!(self, session_exercises::add, user, session, exercise);
                    let found = found.unwrap();
                    (found.session_exercise, vec![found.set])
                }
                Doing::Planned(planned) => {
                    let found =
                        write!(self, session_exercises::add_planned, user, session, planned);
                    let found = found.unwrap();
                    (found.session_exercise, found.sets)
                }
            };
            while ids.len() < done.len() {
                ids.push(write!(self, sets::add, user, session_exercise).unwrap());
            }
            for (set, done) in ids.into_iter().zip(done.iter()) {
                write!(self, sets::save, user, set, done.clone(), at).unwrap();
            }
            added.push(session_exercise);
        }
        (session, added)
    }

    async fn finish(&self, user: UserId, session: SessionId, at: LocalDateTime) {
        write!(self, sessions::start, user, session, at);
        let finished = write!(self, sessions::finish, user, session, at);
        assert_eq!(finished, sessions::Finished::Finished);
    }

    async fn finished(
        &self,
        user: UserId,
        exercises: &[(Doing, &[Done])],
        at: LocalDateTime,
    ) -> (SessionId, Vec<SessionExerciseId>) {
        let (session, added) = self.unfinished(user, exercises, at).await;
        self.finish(user, session, at).await;
        (session, added)
    }

    async fn last_time(
        &self,
        user: UserId,
        session_exercise: SessionExerciseId,
    ) -> Option<LastTime> {
        history::last_time(&self.pool, user, session_exercise)
            .await
            .unwrap()
    }

    async fn best_candidates(
        &self,
        user: UserId,
        exercise: ExerciseId,
    ) -> Vec<(Done, Option<LocalDateTime>)> {
        let found = history::best_candidates(&self.pool, user, exercise)
            .await
            .unwrap();
        found
            .into_iter()
            .map(|set| (set.done, set.logged))
            .collect()
    }
}

fn did(load_kg: i64, reps: u16, rpe_tenths: u8) -> Done {
    Done {
        load: Kg::from_grams(load_kg * 1_000),
        reps: Some(reps),
        rpe: Rpe::from_tenths(rpe_tenths),
        ..Done::EMPTY
    }
}

fn dated(last_time: Option<LastTime>) -> Option<(LocalDateTime, Vec<Done>)> {
    let found = last_time?;
    let done = found.sets.into_iter().map(|set| set.done).collect();
    Some((found.started, done))
}

#[tokio::test]
async fn last_time_follows_the_planned_exercise_before_the_most_recent_one_anywhere() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let day_1 = db.planned(me, "Day 1", squat).await;
    let planned = [did(100, 5, 80), did(90, 8, 80)];
    db.finished(me, &[(Doing::Planned(day_1), &[did(95, 5, 80)])], day(1))
        .await;
    db.finished(me, &[(Doing::Planned(day_1), &planned)], day(2))
        .await;
    let ad_hoc = [did(120, 3, 90)];
    db.finished(me, &[(Doing::Exercise(squat), &ad_hoc)], day(3))
        .await;

    let (_, today) = db
        .unfinished(
            me,
            &[(Doing::Planned(day_1), &[]), (Doing::Exercise(squat), &[])],
            day(4),
        )
        .await;

    assert_eq!(
        dated(db.last_time(me, today[0]).await),
        Some((day(2), planned.to_vec())),
        "through the Planned Exercise"
    );
    assert_eq!(
        dated(db.last_time(me, today[1]).await),
        Some((day(3), ad_hoc.to_vec())),
        "an ad hoc one, by its Exercise"
    );
    let found = db.last_time(me, today[0]).await.unwrap();
    assert_eq!(found.source, AD_HOC_NAME);
}

#[tokio::test]
async fn last_time_falls_back_to_the_exercise_anywhere() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let bench = db.exercise(me, "Bench Press").await;
    let new_workout = db.planned(me, "New Workout", squat).await;
    let bench_day = db.planned(me, "Bench Day", bench).await;
    let squatted = [did(100, 5, 80)];
    db.finished(me, &[(Doing::Exercise(squat), &squatted)], day(1))
        .await;

    let (_, today) = db
        .unfinished(
            me,
            &[
                (Doing::Planned(new_workout), &[]),
                (Doing::Planned(bench_day), &[]),
            ],
            day(2),
        )
        .await;
    assert_eq!(
        dated(db.last_time(me, today[0]).await),
        Some((day(1), squatted.to_vec())),
        "the first Session of a new Workout"
    );
    assert_eq!(db.last_time(me, today[1]).await, None, "never done");

    assert!(write!(db, session_exercises::swap, me, today[1], squat));
    assert_eq!(
        dated(db.last_time(me, today[1]).await),
        Some((day(1), squatted.to_vec())),
        "swapped mid-Session"
    );
}

#[tokio::test]
async fn a_session_exercise_is_never_its_own_last_time() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let day_1 = db.planned(me, "Day 1", squat).await;
    let (_, only) = db
        .finished(
            me,
            &[
                (Doing::Planned(day_1), &[did(100, 5, 80)]),
                (Doing::Exercise(squat), &[did(90, 5, 80)]),
            ],
            day(1),
        )
        .await;

    assert_eq!(db.last_time(me, only[0]).await, None);
    assert_eq!(db.last_time(me, only[1]).await, None);
}

#[tokio::test]
async fn deleted_and_unfinished_sessions_dont_count() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let kept = did(100, 5, 80);
    db.finished(
        me,
        &[(Doing::Exercise(squat), std::slice::from_ref(&kept))],
        day(1),
    )
    .await;
    let (deleted, _) = db
        .finished(me, &[(Doing::Exercise(squat), &[did(140, 5, 80)])], day(2))
        .await;
    assert!(write!(db, sessions::delete, me, deleted, NOW));

    let (_, today) = db
        .unfinished(me, &[(Doing::Exercise(squat), &[did(150, 5, 80)])], day(3))
        .await;

    assert_eq!(
        dated(db.last_time(me, today[0]).await),
        Some((day(1), vec![kept.clone()]))
    );
    assert_eq!(db.best_candidates(me, squat).await, [(kept, Some(day(1)))]);
}

#[tokio::test]
async fn last_time_has_only_filled_in_sets_and_skips_a_session_exercise_without_any() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let done = [did(100, 5, 80), did(0, 0, 0), did(90, 8, 85)];
    let (_, older) = db
        .finished(me, &[(Doing::Exercise(squat), &done)], day(1))
        .await;
    write!(db, sets::add, me, older[0]).unwrap();
    let (later, _) = db
        .finished(me, &[(Doing::Exercise(squat), &[did(60, 5, 80)])], day(2))
        .await;
    write!(db, session_exercises::add, me, later, squat).unwrap();
    let (_, today) = db
        .unfinished(me, &[(Doing::Exercise(squat), &[])], day(3))
        .await;

    assert_eq!(
        dated(db.last_time(me, today[0]).await),
        Some((day(2), vec![did(60, 5, 80)])),
        "the later Session's filled-in Squat, not the empty one added after it finished"
    );

    assert!(write!(db, sessions::delete, me, later, NOW));
    assert_eq!(
        dated(db.last_time(me, today[0]).await),
        Some((day(1), done.to_vec())),
        "in order, without the empty Set added after it finished"
    );
}

#[tokio::test]
async fn best_candidates_keep_the_heaviest_most_recent_set_of_each_type_reps_and_rpe() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let bench = db.exercise(me, "Bench Press").await;
    let (first, squats) = db
        .unfinished(
            me,
            &[
                (
                    Doing::Exercise(squat),
                    &[did(100, 5, 80), did(90, 5, 80), did(200, 0, 0)],
                ),
                (Doing::Exercise(bench), &[did(300, 5, 80)]),
            ],
            day(1),
        )
        .await;
    let myo_rep_set = write!(db, sets::add, me, squats[0]).unwrap();
    write!(db, sets::change_type, me, myo_rep_set, SetType::MyoRep).unwrap();
    let myo_rep = Done {
        mini_sets: vec![4, 4],
        ..did(100, 5, 80)
    };
    write!(db, sets::save, me, myo_rep_set, myo_rep.clone(), day(1)).unwrap();
    db.finish(me, first, day(1)).await;
    db.finished(
        me,
        &[(
            Doing::Exercise(squat),
            &[did(100, 5, 80), did(100, 5, 90), did(80, 12, 0)],
        )],
        day(2),
    )
    .await;
    db.unfinished(me, &[(Doing::Exercise(squat), &[did(150, 5, 80)])], day(3))
        .await;

    assert_eq!(
        db.best_candidates(me, squat).await,
        [
            (myo_rep, Some(day(1))),
            (did(100, 5, 80), Some(day(2))),
            (did(100, 5, 90), Some(day(2))),
            (did(80, 12, 0), Some(day(2))),
        ],
        "not the lighter 90 × 5, the 0-rep Set, Bench Press or today's Set"
    );
}

#[tokio::test]
async fn another_user_cant_see_the_history() {
    let db = TestDb::new().await;
    let alice = db.user("alice@example.com").await;
    let bob = db.user("bob@example.com").await;
    let squat = db.exercise(alice, "Squat").await;
    let bobs_squat = db.exercise(bob, "Squat").await;
    db.finished(
        alice,
        &[(Doing::Exercise(squat), &[did(100, 5, 80)])],
        day(1),
    )
    .await;
    let (_, today) = db
        .unfinished(alice, &[(Doing::Exercise(squat), &[])], day(2))
        .await;
    db.finished(
        bob,
        &[(Doing::Exercise(bobs_squat), &[did(60, 5, 80)])],
        day(1),
    )
    .await;

    assert_eq!(db.last_time(bob, today[0]).await, None);
    assert_eq!(db.best_candidates(bob, squat).await, []);
    assert!(db.last_time(alice, today[0]).await.is_some());
    assert_eq!(
        db.best_candidates(alice, squat).await,
        [(did(100, 5, 80), Some(day(1)))]
    );
}

fn sessions_done(past: Vec<PastSession>) -> Vec<(SessionId, LocalDateTime, Vec<Done>)> {
    past.into_iter()
        .map(|session| {
            assert_eq!(session.source, AD_HOC_NAME);
            let done = session.sets.into_iter().map(|set| set.done).collect();
            (session.id, session.started, done)
        })
        .collect()
}

impl TestDb {
    async fn past_sessions(
        &self,
        user: UserId,
        exercise: ExerciseId,
    ) -> Vec<(SessionId, LocalDateTime, Vec<Done>)> {
        let found = history::past_sessions(&self.pool, user, exercise)
            .await
            .unwrap();
        sessions_done(found)
    }

    async fn progress(&self, user: UserId) -> Vec<(ExerciseId, Option<LocalDateTime>, Vec<Done>)> {
        let last_done = history::last_done(&self.pool, user).await.unwrap();
        let mut candidates = history::all_best_candidates(&self.pool, user)
            .await
            .unwrap();
        let mut found: Vec<_> = last_done
            .into_iter()
            .map(|(exercise, at)| {
                let sets = candidates.remove(&exercise).unwrap_or_default();
                let done = sets.into_iter().map(|set| set.done).collect();
                (exercise, Some(at), done)
            })
            .collect();
        found.extend(candidates.into_iter().map(|(exercise, sets)| {
            (
                exercise,
                None,
                sets.into_iter().map(|set| set.done).collect(),
            )
        }));
        found
    }
}

#[tokio::test]
async fn past_sessions_are_the_finished_ones_with_the_exercise_most_recent_first() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let bench = db.exercise(me, "Bench Press").await;
    let (older, _) = db
        .finished(
            me,
            &[
                (Doing::Exercise(squat), &[did(100, 5, 80), did(90, 8, 85)]),
                (Doing::Exercise(bench), &[did(60, 5, 80)]),
                (Doing::Exercise(squat), &[did(80, 10, 0)]),
            ],
            day(1),
        )
        .await;
    let (later, _) = db
        .finished(me, &[(Doing::Exercise(squat), &[did(110, 3, 90)])], day(3))
        .await;
    let (_, empty) = db
        .finished(me, &[(Doing::Exercise(bench), &[did(65, 5, 80)])], day(4))
        .await;
    let (squat_added_after, _) = db
        .finished(me, &[(Doing::Exercise(bench), &[did(70, 5, 80)])], day(5))
        .await;
    write!(db, session_exercises::add, me, squat_added_after, squat).unwrap();
    write!(db, sets::add, me, empty[0]).unwrap();
    db.unfinished(me, &[(Doing::Exercise(squat), &[did(150, 5, 80)])], day(6))
        .await;

    assert_eq!(
        db.past_sessions(me, squat).await,
        [
            (later, day(3), vec![did(110, 3, 90)]),
            (
                older,
                day(1),
                vec![did(100, 5, 80), did(90, 8, 85), did(80, 10, 0)]
            ),
        ],
        "both Squats of the older Session in order, and not an empty Squat or today's"
    );
    assert_eq!(db.past_sessions(me, bench).await.len(), 3);
}

#[tokio::test]
async fn past_sessions_leave_out_deleted_sessions() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let (kept, _) = db
        .finished(me, &[(Doing::Exercise(squat), &[did(100, 5, 80)])], day(1))
        .await;
    let (deleted, _) = db
        .finished(me, &[(Doing::Exercise(squat), &[did(140, 5, 80)])], day(2))
        .await;
    assert!(write!(db, sessions::delete, me, deleted, NOW));

    assert_eq!(
        db.past_sessions(me, squat).await,
        [(kept, day(1), vec![did(100, 5, 80)])]
    );
    assert_eq!(
        db.progress(me).await,
        [(squat, Some(day(1)), vec![did(100, 5, 80)])]
    );
}

#[tokio::test]
async fn progress_has_each_done_exercises_last_start_and_best_candidates() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let bench = db.exercise(me, "Bench Press").await;
    let never = db.exercise(me, "Deadlift").await;
    db.finished(
        me,
        &[
            (Doing::Exercise(squat), &[did(100, 5, 80), did(90, 5, 80)]),
            (Doing::Exercise(bench), &[did(60, 5, 80)]),
        ],
        day(1),
    )
    .await;
    db.finished(me, &[(Doing::Exercise(squat), &[did(80, 12, 0)])], day(2))
        .await;
    db.unfinished(
        me,
        &[
            (Doing::Exercise(squat), &[did(150, 5, 80)]),
            (Doing::Exercise(never), &[did(200, 1, 100)]),
        ],
        day(3),
    )
    .await;

    let mut found = db.progress(me).await;
    found.sort_by_key(|(exercise, _, _)| *exercise);
    assert_eq!(
        found,
        [
            (squat, Some(day(2)), vec![did(100, 5, 80), did(80, 12, 0)]),
            (bench, Some(day(1)), vec![did(60, 5, 80)]),
        ],
        "not the lighter 90 × 5, today's Sets or the Exercise only done today"
    );
}

#[tokio::test]
async fn another_user_cant_see_past_sessions_or_progress() {
    let db = TestDb::new().await;
    let alice = db.user("alice@example.com").await;
    let bob = db.user("bob@example.com").await;
    let squat = db.exercise(alice, "Squat").await;
    let (session, _) = db
        .finished(
            alice,
            &[(Doing::Exercise(squat), &[did(100, 5, 80)])],
            day(1),
        )
        .await;

    assert_eq!(db.past_sessions(bob, squat).await, []);
    assert_eq!(db.progress(bob).await, []);
    assert_eq!(
        db.past_sessions(alice, squat).await,
        [(session, day(1), vec![did(100, 5, 80)])]
    );
}

#[tokio::test]
async fn history_queries_never_scan_a_user_data_table() {
    let db = TestDb::new().await;
    let source = include_str!("../src/history.rs");
    let queries: Vec<&str> = source
        .split(r#"r#""#)
        .skip(1)
        .filter_map(|rest| rest.split(r##""#"##).next())
        .collect();
    assert_eq!(queries.len(), source.matches("sqlx::query").count());
    assert_ne!(queries.len(), 0);

    for query in queries {
        #[expect(
            clippy::disallowed_methods,
            reason = "EXPLAIN QUERY PLAN wraps each query read from history.rs, so it has no compile-time-checked form"
        )]
        let plan = sqlx::query(AssertSqlSafe(format!("EXPLAIN QUERY PLAN {query}")))
            .fetch_all(&db.pool)
            .await
            .unwrap();
        let steps: Vec<String> = plan.iter().map(|row| row.get("detail")).collect();
        let scans: Vec<&String> = steps
            .iter()
            .filter(|step| {
                step.strip_prefix("SCAN ")
                    .is_some_and(|scanned| !scanned.starts_with('('))
            })
            .collect();
        assert!(scans.is_empty(), "{query}\n{steps:#?}");
        assert!(
            steps.iter().any(|step| step.starts_with("SEARCH ")),
            "{steps:#?}"
        );
    }
}
