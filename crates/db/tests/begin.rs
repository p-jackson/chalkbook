#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::num::NonZeroU8;

use db::{
    exercises::{self, NewExercise},
    planned_exercises, planned_sets, session_exercises,
    sessions::{self, Begun, NewSession},
    sets,
    workouts::{self, Deleted, NewWorkout},
};
use domain::{
    account::Email,
    exercise::ExerciseName,
    model::{ExerciseId, Instant, Kg, LocalDateTime, Rpe, SessionId, UserId, WorkoutId},
    planned_set::{RepRange, Targets},
    session::{Done, Log, Status},
    workout::{NextUp, WorkoutName},
};
use tempfile::TempDir;

const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);
const MINUTE: i64 = 60_000;

fn local(minutes: i64) -> LocalDateTime {
    LocalDateTime::from_millis(1_767_650_400_000 + minutes * MINUTE)
}

struct TestDb {
    pool: db::Pool,
    _dir: TempDir,
}

macro_rules! write {
    ($db:expr, $function:path $(, $arg:expr)* $(,)?) => {{
        let mut tx = db::write_tx(&$db.pool).await.unwrap();
        let result = $function(&mut tx $(, $arg)*).await.unwrap();
        tx.commit().await.unwrap();
        result
    }};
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
            NewExercise::Created(id) => id,
            NewExercise::NameTaken(holder) => panic!("taken by {holder:?}"),
        }
    }

    async fn workout(&self, user: UserId, name: &str, planned: &[(&str, &[Targets])]) -> WorkoutId {
        let name = WorkoutName::parse(name).unwrap();
        let workout = match write!(self, workouts::create, user, &name) {
            NewWorkout::Created(id) => id,
            NewWorkout::NameTaken(holder) => panic!("taken by {holder}"),
        };
        for (exercise, sets) in planned {
            let exercise = self.exercise(user, exercise).await;
            write!(self, planned_exercises::add, user, workout, exercise, sets).unwrap();
        }
        workout
    }

    async fn begin(&self, user: UserId, workout: WorkoutId) -> SessionId {
        match write!(self, sessions::begin, user, workout, NOW) {
            Begun::Created { session, .. } => session,
            other @ (Begun::AlreadyUnfinished(_) | Begun::NotFound) => panic!("{other:?}"),
        }
    }

    async fn log(&self, user: UserId, session: SessionId) -> Log {
        sessions::log(&self.pool, user, session)
            .await
            .unwrap()
            .unwrap()
    }

    async fn boxes(&self, user: UserId, session: SessionId) -> Vec<(String, Vec<(Targets, bool)>)> {
        let log = self.log(user, session).await;
        log.exercises
            .into_iter()
            .map(|exercise| {
                let sets = exercise.sets.iter();
                let boxes = sets.map(|set| (set.targets, set.is_extra)).collect();
                (exercise.name, boxes)
            })
            .collect()
    }

    async fn fill(&self, user: UserId, session: SessionId, per_exercise: &[usize]) {
        let log = self.log(user, session).await;
        for (exercise, count) in log.exercises.iter().zip(per_exercise) {
            let mut ids: Vec<_> = exercise.sets.iter().map(|set| set.id).collect();
            while ids.len() < *count {
                ids.push(write!(self, sets::add, user, exercise.id).unwrap());
            }
            for set in ids.into_iter().take(*count) {
                write!(self, sets::save, user, set, did(), local(0)).unwrap();
            }
        }
    }

    async fn finish(&self, user: UserId, session: SessionId, ended: i64) {
        write!(self, sessions::start, user, session, local(ended - 30));
        write!(self, sessions::finish, user, session, local(ended));
    }

    async fn done(&self, user: UserId, workout: WorkoutId, per_exercise: &[usize], ended: i64) {
        let session = self.begin(user, workout).await;
        self.fill(user, session, per_exercise).await;
        self.finish(user, session, ended).await;
    }

    async fn ad_hoc(&self, user: UserId, exercise: &str, sets: usize, ended: i64) -> SessionId {
        let session = match write!(self, sessions::create, user, NOW) {
            NewSession::Created(id) => id,
            NewSession::AlreadyUnfinished(id) => panic!("{id:?} is unfinished"),
        };
        let exercise = exercises::active(&self.pool, user)
            .await
            .unwrap()
            .into_iter()
            .find(|found| found.name == exercise)
            .unwrap()
            .id;
        write!(self, session_exercises::add, user, session, exercise).unwrap();
        self.fill(user, session, &[sets]).await;
        self.finish(user, session, ended).await;
        session
    }

    async fn next_up(&self, user: UserId) -> NextUp {
        workouts::next_up(&self.pool, user).await.unwrap()
    }

    async fn followed(&self, user: UserId, workout: WorkoutId) -> bool {
        workouts::followed(&self.pool, user, workout).await.unwrap()
    }
}

fn did() -> Done {
    Done {
        load: Kg::from_grams(100_000),
        reps: Some(5),
        rpe: Rpe::from_tenths(80),
        ..Done::EMPTY
    }
}

fn straight(reps: u8) -> Targets {
    let reps = NonZeroU8::new(reps);
    Targets::Straight {
        reps: RepRange::new(reps, reps).unwrap(),
        rpe: Rpe::from_tenths(80),
    }
}

fn backoff() -> Targets {
    Targets::Backoff {
        reps: RepRange::new(NonZeroU8::new(4), NonZeroU8::new(6)).unwrap(),
        rpe: Rpe::from_tenths(80),
        percent: NonZeroU8::new(85),
    }
}

fn planned(sets: &[Targets]) -> Vec<(Targets, bool)> {
    sets.iter().map(|targets| (*targets, false)).collect()
}

fn extra(targets: Targets, count: usize) -> Vec<(Targets, bool)> {
    vec![(targets, true); count]
}

fn after(name: &str, id: WorkoutId) -> NextUp {
    NextUp::Workout {
        id,
        after: name.to_owned(),
    }
}

#[tokio::test]
async fn begin_copies_the_plan_into_a_not_started_session_named_after_the_workout() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db
        .workout(
            me,
            "Day 1",
            &[
                ("Squat", &[straight(3), backoff(), backoff()]),
                ("Bench Press", &[straight(5)]),
                ("Plank", &[]),
            ],
        )
        .await;

    let session = db.begin(me, day).await;

    let log = db.log(me, session).await;
    assert_eq!(log.session.name, "Day 1");
    assert_eq!(log.session.status, Status::NotStarted);
    assert_eq!(
        db.boxes(me, session).await,
        [
            (
                "Squat".to_owned(),
                planned(&[straight(3), backoff(), backoff()])
            ),
            ("Bench Press".to_owned(), planned(&[straight(5)])),
            ("Plank".to_owned(), vec![]),
        ]
    );
    let sessions_unfinished = sessions::unfinished(&db.pool, me).await.unwrap();
    assert_eq!(sessions_unfinished.unwrap().session.id, session);
}

#[tokio::test]
async fn more_sets_last_time_through_a_planned_exercise_become_extra_sets() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db
        .workout(
            me,
            "Day 1",
            &[
                ("Squat", &[straight(3), backoff()]),
                ("Bench Press", &[straight(5); 3]),
            ],
        )
        .await;
    db.done(me, day, &[4, 1], 0).await;

    let session = db.begin(me, day).await;

    assert_eq!(
        db.boxes(me, session).await,
        [
            (
                "Squat".to_owned(),
                [planned(&[straight(3), backoff()]), extra(backoff(), 2)].concat()
            ),
            ("Bench Press".to_owned(), planned(&[straight(5); 3])),
        ]
    );
}

#[tokio::test]
async fn editing_the_plan_down_after_doing_more_leaves_one_extra_set() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db
        .workout(me, "Day 1", &[("Squat", &[straight(5); 4])])
        .await;
    db.done(me, day, &[4], 0).await;
    let plan = workouts::plan(&db.pool, me, day).await.unwrap().unwrap();
    let last = plan.exercises[0].sets[3].id;
    write!(db, planned_sets::delete, me, last);

    let session = db.begin(me, day).await;

    assert_eq!(
        db.boxes(me, session).await,
        [(
            "Squat".to_owned(),
            [planned(&[straight(5); 3]), extra(straight(5), 1)].concat()
        )]
    );
}

#[tokio::test]
async fn only_the_most_recent_finished_session_through_the_planned_exercise_counts() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let other = db.workout(me, "Day 2", &[("Front Squat", &[])]).await;
    db.done(me, day, &[3], 0).await;
    db.done(me, day, &[2], 60).await;
    db.ad_hoc(me, "Squat", 6, 120).await;
    db.done(me, other, &[5], 180).await;
    let deleted = db.begin(me, day).await;
    db.fill(me, deleted, &[5]).await;
    db.finish(me, deleted, 240).await;
    write!(db, sessions::delete, me, deleted, NOW);

    let session = db.begin(me, day).await;

    assert_eq!(
        db.boxes(me, session).await,
        [(
            "Squat".to_owned(),
            [planned(&[straight(5)]), extra(straight(5), 1)].concat()
        )]
    );
}

#[tokio::test]
async fn a_swapped_session_exercise_no_longer_counts_for_its_planned_exercise() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    db.done(me, day, &[2], 0).await;
    let swapped = db.begin(me, day).await;
    let front_squat = db.exercise(me, "Front Squat").await;
    let squat = db.log(me, swapped).await.exercises[0].id;
    assert!(write!(db, session_exercises::swap, me, squat, front_squat));
    db.fill(me, swapped, &[4]).await;
    db.finish(me, swapped, 60).await;

    let session = db.begin(me, day).await;

    assert_eq!(
        db.boxes(me, session).await,
        [(
            "Squat".to_owned(),
            [planned(&[straight(5)]), extra(straight(5), 1)].concat()
        )]
    );
}

#[tokio::test]
async fn later_edits_to_the_workout_never_change_a_begun_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let session = db.begin(me, day).await;
    let before = db.boxes(me, session).await;
    let plan = workouts::plan(&db.pool, me, day).await.unwrap().unwrap();
    let squat = plan.exercises[0].id;

    write!(db, planned_sets::add, me, squat, backoff()).unwrap();
    let bench = db.exercise(me, "Bench Press").await;
    write!(db, planned_exercises::add, me, day, bench, &[straight(8)]).unwrap();

    assert_eq!(db.boxes(me, session).await, before);
}

#[tokio::test]
async fn begin_is_refused_while_a_session_is_unfinished_and_for_an_archived_workout() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let archived = db.workout(me, "Old Day", &[("Dip", &[])]).await;
    write!(db, workouts::archive, me, archived, NOW);
    let unfinished = db.begin(me, day).await;

    assert_eq!(
        write!(db, sessions::begin, me, day, NOW),
        Begun::AlreadyUnfinished(unfinished)
    );
    write!(db, sessions::delete, me, unfinished, NOW);
    assert_eq!(
        write!(db, sessions::begin, me, archived, NOW),
        Begun::NotFound
    );
    assert_eq!(sessions::unfinished(&db.pool, me).await.unwrap(), None);
    write!(db, workouts::unarchive, me, archived);
    assert!(matches!(
        write!(db, sessions::begin, me, archived, NOW),
        Begun::Created { .. }
    ));
}

#[tokio::test]
async fn next_up_is_the_next_of_the_workout_behind_the_last_finished_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let two = db
        .workout(me, "Day 2", &[("Bench Press", &[straight(5)])])
        .await;
    let alone = db.workout(me, "Arms", &[("Curl", &[straight(8)])]).await;
    write!(db, workouts::set_next, me, one, Some(two));
    write!(db, workouts::set_next, me, two, Some(two));
    assert_eq!(db.next_up(me).await, NextUp::Nothing);

    db.done(me, one, &[1], 0).await;
    assert_eq!(db.next_up(me).await, after("Day 1", two));

    let unfinished = db.begin(me, alone).await;
    assert_eq!(db.next_up(me).await, after("Day 1", two));
    db.fill(me, unfinished, &[1]).await;
    db.finish(me, unfinished, 60).await;
    assert_eq!(db.next_up(me).await, NextUp::Nothing);

    db.done(me, two, &[1], 120).await;
    assert_eq!(db.next_up(me).await, after("Day 2", two));

    let ad_hoc = db.ad_hoc(me, "Squat", 1, 180).await;
    assert_eq!(db.next_up(me).await, NextUp::AfterAdHoc);

    write!(db, sessions::delete, me, ad_hoc, NOW);
    assert_eq!(db.next_up(me).await, after("Day 2", two));
}

#[tokio::test]
async fn archiving_the_workout_behind_the_last_session_keeps_its_next_suggested() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let two = db
        .workout(me, "Day 2", &[("Bench Press", &[straight(5)])])
        .await;
    write!(db, workouts::set_next, me, one, Some(two));
    write!(db, workouts::set_next, me, two, Some(one));
    db.done(me, one, &[1], 0).await;

    write!(db, workouts::archive, me, one, NOW);
    assert_eq!(db.next_up(me).await, after("Day 1", two));

    write!(db, workouts::archive, me, two, NOW);
    assert_eq!(db.next_up(me).await, NextUp::Nothing);
}

#[tokio::test]
async fn a_followed_workout_is_archived_not_deleted_even_once_its_session_is() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let day = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let unused = db.workout(me, "Day 2", &[]).await;
    let session = db.begin(me, day).await;
    write!(db, sessions::delete, me, session, NOW);

    assert!(db.followed(me, day).await);
    assert!(!db.followed(me, unused).await);
    assert_eq!(write!(db, workouts::delete, me, day), Deleted::Followed);
    assert!(workouts::plan(&db.pool, me, day).await.unwrap().is_some());
    assert_eq!(write!(db, workouts::delete, me, unused), Deleted::Deleted);
}

#[tokio::test]
async fn another_user_cant_begin_a_workout_or_see_what_follows() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let one = db.workout(me, "Day 1", &[("Squat", &[straight(5)])]).await;
    let two = db.workout(me, "Day 2", &[]).await;
    write!(db, workouts::set_next, me, one, Some(two));
    db.done(me, one, &[1], 0).await;

    assert_eq!(write!(db, sessions::begin, you, one, NOW), Begun::NotFound);
    assert_eq!(sessions::unfinished(&db.pool, you).await.unwrap(), None);
    assert_eq!(db.next_up(you).await, NextUp::Nothing);
    assert!(!db.followed(you, one).await);
    assert_eq!(db.next_up(me).await, after("Day 1", two));
}
