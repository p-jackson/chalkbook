#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::num::NonZeroU8;

use db::{
    exercises::{self, NewExercise, Removed},
    session_exercises,
    sessions::{self, Finished, NewSession, Restored, TimesChanged},
    sets,
};
use domain::{
    account::Email,
    clock::{Clock, FrozenClock},
    exercise::ExerciseName,
    model::{
        ExerciseId, Instant, Kg, LocalDateTime, PlannedExerciseId, Rpe, SessionId, SetId, SetType,
        UserId,
    },
    planned_set::{RepRange, Targets},
    session::{self as session_rules, AD_HOC_NAME, Done, Log, PURGE_AFTER, Status},
    workout::{Direction, WorkoutName},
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

    async fn session(&self, user: UserId) -> SessionId {
        match write!(self, sessions::create, user, NOW) {
            NewSession::Created(id) => id,
            NewSession::AlreadyUnfinished(id) => panic!("{id:?} is unfinished"),
        }
    }

    async fn log(&self, user: UserId, session: SessionId) -> Log {
        sessions::log(&self.pool, user, session)
            .await
            .unwrap()
            .unwrap()
    }

    async fn add(&self, user: UserId, session: SessionId, name: &str) -> ExerciseId {
        let exercise = self.exercise(user, name).await;
        write!(self, session_exercises::add, user, session, exercise).unwrap();
        exercise
    }

    async fn set_ids(&self, user: UserId, session: SessionId) -> Vec<SetId> {
        let log = self.log(user, session).await;
        let sets = log.exercises.into_iter().flat_map(|exercise| exercise.sets);
        sets.map(|set| set.id).collect()
    }

    async fn names(&self, user: UserId, session: SessionId) -> Vec<String> {
        let log = self.log(user, session).await;
        log.exercises.into_iter().map(|found| found.name).collect()
    }

    async fn done(&self, user: UserId, session: SessionId) -> Vec<Done> {
        let log = self.log(user, session).await;
        let sets = log.exercises.into_iter().flat_map(|exercise| exercise.sets);
        sets.map(|set| set.done).collect()
    }

    async fn save(&self, user: UserId, set: SetId, done: Done, at: LocalDateTime) {
        write!(self, sets::save, user, set, done, at).unwrap();
    }

    async fn finished(&self, user: UserId, started: i64, ended: i64) -> SessionId {
        let session = self.session(user).await;
        self.add(user, session, &format!("Lift {}", session.get()))
            .await;
        let set = self
            .set_ids(user, session)
            .await
            .into_iter()
            .next()
            .unwrap();
        self.save(user, set, did(100, 5, 80), local(started)).await;
        write!(self, sessions::start, user, session, local(started));
        write!(self, sessions::finish, user, session, local(ended));
        session
    }

    async fn listed(&self, user: UserId) -> Vec<SessionId> {
        let list = sessions::list(&self.pool, user).await.unwrap();
        list.into_iter().map(|found| found.session.id).collect()
    }

    async fn planned(&self, user: UserId, exercise: &str, sets: &[Targets]) -> PlannedExerciseId {
        let name = WorkoutName::parse(&format!("{exercise} Day")).unwrap();
        let exercise = self.exercise(user, exercise).await;
        let workout = match write!(self, db::workouts::create, user, &name) {
            db::workouts::NewWorkout::Created(id) => id,
            db::workouts::NewWorkout::NameTaken(holder) => panic!("taken by {holder}"),
        };
        write!(
            self,
            db::planned_exercises::add,
            user, workout, exercise, sets
        )
        .unwrap()
    }
}

fn did(load_kg: i64, reps: u16, rpe: u8) -> Done {
    Done {
        load: Kg::from_grams(load_kg * 1_000),
        reps: Some(reps),
        rpe: Rpe::from_tenths(rpe),
        ..Done::EMPTY
    }
}

fn backoff_4_to_6_at_8_by_85() -> Targets {
    Targets::Backoff {
        reps: RepRange::new(NonZeroU8::new(4), NonZeroU8::new(6)).unwrap(),
        rpe: Rpe::from_tenths(80),
        percent: NonZeroU8::new(85),
    }
}

fn of_type(set_type: SetType) -> Targets {
    domain::planned_set::with_type(Targets::EMPTY, set_type)
}

fn only_load(load_kg: i64) -> Done {
    Done {
        load: Kg::from_grams(load_kg * 1_000),
        ..Done::EMPTY
    }
}

#[tokio::test]
async fn a_new_session_is_ad_hoc_empty_and_not_started() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;

    let id = db.session(me).await;

    let log = db.log(me, id).await;
    assert_eq!(log.session.name, AD_HOC_NAME);
    assert_eq!(log.session.status, Status::NotStarted);
    assert_eq!(log.exercises, []);
}

#[tokio::test]
async fn a_second_unfinished_session_is_refused_until_the_first_is_finished() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let first = db.session(me).await;
    db.add(me, first, "Squat").await;

    assert_eq!(
        write!(db, sessions::create, me, NOW),
        NewSession::AlreadyUnfinished(first)
    );

    let set = db.set_ids(me, first).await[0];
    db.save(me, set, did(100, 5, 80), local(0)).await;
    assert_eq!(
        write!(db, sessions::finish, me, first, local(30)),
        Finished::Finished
    );
    assert!(matches!(
        write!(db, sessions::create, me, NOW),
        NewSession::Created(second) if second != first
    ));
}

#[tokio::test]
async fn two_racing_creates_make_one_unfinished_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let mut first = db::write_tx(&db.pool).await.unwrap();
    let racing = {
        let pool = db.pool.clone();
        tokio::spawn(async move {
            let mut second = db::write_tx(&pool).await.unwrap();
            let created = sessions::create(&mut second, me, NOW).await.unwrap();
            second.commit().await.unwrap();
            created
        })
    };

    let won = sessions::create(&mut first, me, NOW).await.unwrap();
    first.commit().await.unwrap();
    let lost = racing.await.unwrap();

    let NewSession::Created(id) = won else {
        panic!("the first transaction lost: {won:?}");
    };
    assert_eq!(lost, NewSession::AlreadyUnfinished(id));
}

#[tokio::test]
async fn the_database_itself_refuses_a_second_unfinished_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    db.session(me).await;

    #[expect(
        clippy::disallowed_methods,
        reason = "bypasses `db` on purpose: the database must refuse this by itself"
    )]
    let inserted = sqlx::query("INSERT INTO sessions (user_id, created_at) VALUES (?, ?)")
        .bind(me.get())
        .bind(NOW.unix_millis())
        .execute(&db.pool)
        .await;

    let error = inserted.unwrap_err();
    assert!(
        error
            .as_database_error()
            .is_some_and(sqlx::error::DatabaseError::is_unique_violation),
        "{error}"
    );
}

#[tokio::test]
async fn a_deleted_session_doesnt_count_as_unfinished() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let deleted = db.session(me).await;

    assert!(write!(db, sessions::delete, me, deleted, NOW));

    assert!(sessions::unfinished(&db.pool, me).await.unwrap().is_none());
    db.session(me).await;
}

#[tokio::test]
async fn an_added_exercise_gets_one_empty_set_with_no_targets() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;

    let squat = db.add(me, session, "Squat").await;

    let log = db.log(me, session).await;
    let [added] = log.exercises.as_slice() else {
        panic!("{log:?}");
    };
    assert_eq!(added.exercise, squat);
    assert_eq!(added.name, "Squat");
    assert_eq!(added.load_step, Kg::from_grams(1_250));
    let [set] = added.sets.as_slice() else {
        panic!("{added:?}");
    };
    assert_eq!(set.targets, Targets::EMPTY);
    assert!(!set.is_extra);
    assert_eq!(set.done, Done::EMPTY);
    assert_eq!(set.logged, None);
}

#[tokio::test]
async fn an_added_set_copies_the_type_and_targets_of_the_one_before() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let planned = db
        .planned(me, "Squat", &[backoff_4_to_6_at_8_by_85()])
        .await;
    let added = write!(db, session_exercises::add_planned, me, session, planned).unwrap();
    let exercise = added.session_exercise;
    db.save(me, added.sets[0], did(100, 5, 80), local(0)).await;

    write!(db, sets::add, me, exercise).unwrap();

    let log = db.log(me, session).await;
    let [_, added] = log.exercises[0].sets.as_slice() else {
        panic!("{log:?}");
    };
    assert_eq!(added.targets, backoff_4_to_6_at_8_by_85());
    assert_eq!(added.done, Done::EMPTY);
}

#[tokio::test]
async fn a_planned_exercise_is_added_with_a_set_per_planned_set_and_its_targets() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Bench Press").await;
    let top_set = Targets::Straight {
        reps: RepRange::new(NonZeroU8::new(1), NonZeroU8::new(3)).unwrap(),
        rpe: Rpe::from_tenths(80),
    };
    let plan = [
        top_set,
        backoff_4_to_6_at_8_by_85(),
        of_type(SetType::ToFailure),
    ];
    let planned = db.planned(me, "Squat", &plan).await;

    let added = write!(db, session_exercises::add_planned, me, session, planned).unwrap();

    let log = db.log(me, session).await;
    let [_, squat] = log.exercises.as_slice() else {
        panic!("{log:?}");
    };
    assert_eq!(squat.id, added.session_exercise);
    assert_eq!(squat.name, "Squat");
    let ids: Vec<SetId> = squat.sets.iter().map(|set| set.id).collect();
    assert_eq!(ids, added.sets);
    let targets: Vec<Targets> = squat.sets.iter().map(|set| set.targets).collect();
    assert_eq!(targets, plan);
    assert!(
        squat
            .sets
            .iter()
            .all(|set| set.done == Done::EMPTY && !set.is_extra)
    );
}

#[tokio::test]
async fn a_set_keeps_only_what_its_set_type_records() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let plan = [
        of_type(SetType::Straight),
        of_type(SetType::MyoRep),
        of_type(SetType::ToFailure),
    ];
    let planned = db.planned(me, "Lat Pulldown", &plan).await;
    let added = write!(db, session_exercises::add_planned, me, session, planned).unwrap();
    let everything = Done {
        partial_reps: Some(3),
        mini_sets: vec![4, 4, 3],
        ..did(60, 12, 90)
    };

    for set in &added.sets {
        db.save(me, *set, everything.clone(), local(0)).await;
    }

    assert_eq!(
        db.done(me, session).await,
        [
            did(60, 12, 90),
            Done {
                mini_sets: vec![4, 4, 3],
                ..did(60, 12, 90)
            },
            Done {
                partial_reps: Some(3),
                rpe: None,
                ..did(60, 12, 90)
            },
        ]
    );
}

#[tokio::test]
async fn changing_a_sets_type_keeps_load_reps_rpe_and_drops_the_rest() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let planned = db
        .planned(
            me,
            "Squat",
            &[backoff_4_to_6_at_8_by_85(), of_type(SetType::MyoRep)],
        )
        .await;
    let added = write!(db, session_exercises::add_planned, me, session, planned).unwrap();
    let [backoff, myo_rep] = added.sets.as_slice() else {
        panic!("{added:?}");
    };
    db.save(me, *backoff, did(120, 5, 80), local(0)).await;
    let myo_rep_done = Done {
        mini_sets: vec![4, 3],
        ..did(60, 12, 90)
    };
    db.save(me, *myo_rep, myo_rep_done, local(1)).await;
    let before = db.log(me, session).await;

    let changed = write!(db, sets::change_type, me, *backoff, SetType::Straight);
    let failed = write!(db, sets::change_type, me, *myo_rep, SetType::ToFailure);

    assert_eq!(changed, Some(session));
    assert_eq!(failed, Some(session));
    let log = db.log(me, session).await;
    let [straight, to_failure] = log.exercises[0].sets.as_slice() else {
        panic!("{log:?}");
    };
    assert_eq!(
        straight.targets,
        Targets::Straight {
            reps: RepRange::new(NonZeroU8::new(4), NonZeroU8::new(6)).unwrap(),
            rpe: Rpe::from_tenths(80),
        }
    );
    assert_eq!(straight.done, did(120, 5, 80));
    assert_eq!(to_failure.targets, of_type(SetType::ToFailure));
    assert_eq!(
        to_failure.done,
        Done {
            rpe: None,
            ..did(60, 12, 0)
        }
    );
    assert_eq!(
        (straight.logged, to_failure.logged),
        (
            before.exercises[0].sets[0].logged,
            before.exercises[0].sets[1].logged
        )
    );
}

#[tokio::test]
async fn a_set_is_stamped_when_it_first_has_reps_and_keeps_that_time() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let set = db.set_ids(me, session).await[0];
    let logged = || async { db.log(me, session).await.exercises[0].sets[0].logged };

    db.save(me, set, only_load(100), local(0)).await;
    assert_eq!(logged().await, None, "a Load alone isn't filled in");

    db.save(me, set, did(100, 0, 80), local(1)).await;
    assert_eq!(logged().await, Some(local(1)), "0 reps is filled in");

    db.save(me, set, did(100, 5, 90), local(5)).await;
    assert_eq!(logged().await, Some(local(1)));
    assert_eq!(db.done(me, session).await, [did(100, 5, 90)]);

    db.save(me, set, only_load(100), local(6)).await;
    assert_eq!(logged().await, None);
}

#[tokio::test]
async fn start_keeps_the_first_start() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;

    assert!(write!(db, sessions::start, me, session, local(0)));
    assert!(write!(db, sessions::start, me, session, local(10)));

    assert_eq!(
        db.log(me, session).await.session.status,
        Status::InProgress { started: local(0) }
    );
}

#[tokio::test]
async fn finish_drops_empty_sets_and_the_exercises_left_without_any() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    db.add(me, session, "Bench Press").await;
    db.add(me, session, "Deadlift").await;
    let squat = db.log(me, session).await.exercises[0].id;
    write!(db, sets::add, me, squat).unwrap();
    let ids = db.set_ids(me, session).await;
    write!(db, sessions::start, me, session, local(0));
    db.save(me, ids[0], did(100, 5, 80), local(10)).await;
    db.save(me, ids[1], only_load(100), local(12)).await;
    db.save(me, ids[3], did(180, 3, 90), local(40)).await;

    assert_eq!(
        write!(db, sessions::finish, me, session, local(60)),
        Finished::Finished
    );

    let log = db.log(me, session).await;
    assert_eq!(
        log.session.status,
        Status::Finished {
            started: local(0),
            ended: local(60),
        }
    );
    assert_eq!(db.names(me, session).await, ["Squat", "Deadlift"]);
    assert_eq!(
        db.done(me, session).await,
        [did(100, 5, 80), did(180, 3, 90)]
    );
}

#[tokio::test]
async fn finishing_without_start_starts_at_the_first_filled_in_set() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    db.add(me, session, "Bench Press").await;
    let ids = db.set_ids(me, session).await;
    db.save(me, ids[1], did(80, 8, 80), local(5)).await;
    db.save(me, ids[0], did(100, 5, 80), local(20)).await;

    write!(db, sessions::finish, me, session, local(30));

    assert_eq!(
        db.log(me, session).await.session.status,
        Status::Finished {
            started: local(5),
            ended: local(30),
        }
    );
}

#[tokio::test]
async fn a_session_never_ends_before_it_starts() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let set = db.set_ids(me, session).await[0];
    db.save(me, set, did(100, 5, 80), local(0)).await;
    write!(db, sessions::start, me, session, local(20));

    write!(db, sessions::finish, me, session, local(0));

    assert_eq!(
        db.log(me, session).await.session.status,
        Status::Finished {
            started: local(20),
            ended: local(20),
        }
    );
}

#[tokio::test]
async fn a_session_with_nothing_filled_in_cant_finish() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let set = db.set_ids(me, session).await[0];
    write!(db, sessions::start, me, session, local(0));
    db.save(me, set, only_load(100), local(1)).await;

    assert_eq!(
        write!(db, sessions::finish, me, session, local(30)),
        Finished::NothingFilledIn
    );

    let log = db.log(me, session).await;
    assert_eq!(log.session.status, Status::InProgress { started: local(0) });
    assert_eq!(db.done(me, session).await, [only_load(100)]);
    assert_eq!(
        write!(db, sessions::finish, me, session, local(30)),
        Finished::NothingFilledIn
    );
}

#[tokio::test]
async fn a_finished_session_cant_start_or_finish_again() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let set = db.set_ids(me, session).await[0];
    db.save(me, set, did(100, 5, 80), local(0)).await;
    write!(db, sessions::finish, me, session, local(30));

    assert!(!write!(db, sessions::start, me, session, local(40)));
    assert_eq!(
        write!(db, sessions::finish, me, session, local(40)),
        Finished::NotFound
    );
}

#[tokio::test]
async fn summaries_count_filled_in_sets_and_know_the_last_one() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    assert_eq!(sessions::unfinished(&db.pool, me).await.unwrap(), None);
    assert_eq!(sessions::last_finished(&db.pool, me).await.unwrap(), None);
    let first = db.session(me).await;
    db.add(me, first, "Squat").await;
    let set = db.set_ids(me, first).await[0];
    db.save(me, set, did(100, 5, 80), local(10)).await;
    write!(db, sessions::finish, me, first, local(30));
    let second = db.session(me).await;
    db.add(me, second, "Front Squat").await;
    db.add(me, second, "Bench Press").await;
    let ids = db.set_ids(me, second).await;
    write!(db, sessions::start, me, second, local(100));
    db.save(me, ids[0], did(100, 5, 80), local(110)).await;

    let unfinished = sessions::unfinished(&db.pool, me).await.unwrap().unwrap();
    assert_eq!(unfinished.session.id, second);
    assert_eq!(unfinished.session.name, AD_HOC_NAME);
    assert_eq!(
        unfinished.session.status,
        Status::InProgress {
            started: local(100)
        }
    );
    assert_eq!((unfinished.filled_in, unfinished.sets), (1, 2));
    assert_eq!(unfinished.last_logged, Some(local(110)));

    let last = sessions::last_finished(&db.pool, me)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(last.session.id, first);
    assert_eq!((last.filled_in, last.sets), (1, 1));
}

#[tokio::test]
async fn session_exercises_move_one_place_and_stop_at_the_ends() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    for name in ["A", "Gap", "B", "C"] {
        db.add(me, session, name).await;
    }
    let ids: Vec<_> = db
        .log(me, session)
        .await
        .exercises
        .iter()
        .map(|e| e.id)
        .collect();
    let (a, gap, c) = (ids[0], ids[1], ids[3]);
    assert!(write!(db, session_exercises::remove, me, gap));

    for (moved, direction, order) in [
        (a, Direction::Down, ["B", "A", "C"]),
        (a, Direction::Down, ["B", "C", "A"]),
        (a, Direction::Down, ["B", "C", "A"]),
        (c, Direction::Up, ["C", "B", "A"]),
        (c, Direction::Up, ["C", "B", "A"]),
    ] {
        assert!(write!(db, session_exercises::shift, me, moved, direction));
        assert_eq!(db.names(me, session).await, order);
    }
}

#[tokio::test]
async fn swapping_changes_the_exercise_and_keeps_the_sets() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let exercise = db.log(me, session).await.exercises[0].id;
    let set = db.set_ids(me, session).await[0];
    db.save(me, set, did(100, 5, 80), local(0)).await;
    let front_squat = db.exercise(me, "Front Squat").await;
    let archived = db.exercise(me, "Good Morning").await;
    write!(db, exercises::archive, me, archived, NOW);

    assert!(write!(
        db,
        session_exercises::swap,
        me, exercise, front_squat
    ));
    assert!(!write!(db, session_exercises::swap, me, exercise, archived));

    assert_eq!(db.names(me, session).await, ["Front Squat"]);
    assert_eq!(db.done(me, session).await, [did(100, 5, 80)]);
}

#[tokio::test]
async fn an_archived_exercise_cant_be_added() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let archived = db.exercise(me, "Good Morning").await;
    write!(db, exercises::archive, me, archived, NOW);

    assert_eq!(
        write!(db, session_exercises::add, me, session, archived),
        None
    );
}

#[tokio::test]
async fn an_exercise_in_a_session_is_archived_not_deleted_even_once_the_session_is() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let squat = db.add(me, session, "Squat").await;
    write!(db, sessions::delete, me, session, NOW);

    assert!(write!(db, exercises::is_in_use, me, squat));
    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Archived
    );
}

#[tokio::test]
async fn removing_its_last_session_exercise_frees_an_exercise() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    let squat = db.add(me, session, "Squat").await;
    let exercise = db.log(me, session).await.exercises[0].id;

    assert!(write!(db, session_exercises::remove, me, exercise));

    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Deleted
    );
}

#[tokio::test]
async fn a_deleted_finished_session_is_invisible() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let set = db.set_ids(me, session).await[0];
    db.save(me, set, did(100, 5, 80), local(0)).await;
    write!(db, sessions::finish, me, session, local(30));

    assert!(write!(db, sessions::delete, me, session, NOW));

    assert_eq!(sessions::log(&db.pool, me, session).await.unwrap(), None);
    assert_eq!(sessions::last_finished(&db.pool, me).await.unwrap(), None);
}

#[tokio::test]
async fn a_deleted_unfinished_session_and_everything_in_it_is_invisible() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let log = db.log(me, session).await;
    let exercise = log.exercises[0].id;
    let set = log.exercises[0].sets[0].id;
    db.save(me, set, did(100, 5, 80), local(0)).await;
    let bench = db.exercise(me, "Bench Press").await;

    assert!(write!(db, sessions::delete, me, session, NOW));

    assert_eq!(sessions::log(&db.pool, me, session).await.unwrap(), None);
    assert_eq!(sessions::unfinished(&db.pool, me).await.unwrap(), None);
    assert!(!write!(db, sessions::start, me, session, local(1)));
    assert_eq!(
        write!(db, sessions::finish, me, session, local(1)),
        Finished::NotFound
    );
    assert!(!write!(db, sessions::delete, me, session, NOW));
    assert_eq!(write!(db, session_exercises::add, me, session, bench), None);
    assert!(!write!(db, session_exercises::swap, me, exercise, bench));
    assert!(!write!(
        db,
        session_exercises::shift,
        me,
        exercise,
        Direction::Down
    ));
    assert!(!write!(db, session_exercises::remove, me, exercise));
    assert_eq!(write!(db, sets::add, me, exercise), None);
    assert_eq!(
        write!(db, sets::save, me, set, did(1, 1, 80), local(1)),
        None
    );
    assert_eq!(
        write!(db, sets::change_type, me, set, SetType::Backoff),
        None
    );
    let planned = db.planned(me, "Deadlift", &[Targets::EMPTY]).await;
    assert_eq!(
        write!(db, session_exercises::add_planned, me, session, planned),
        None
    );
}

#[tokio::test]
async fn another_user_cant_see_or_change_a_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let mine = db.session(me).await;
    let squat = db.add(me, mine, "Squat").await;
    let log = db.log(me, mine).await;
    let exercise = log.exercises[0].id;
    let set = log.exercises[0].sets[0].id;
    db.save(me, set, did(100, 5, 80), local(0)).await;
    let before = db.log(me, mine).await;
    let yours = db.session(you).await;
    let dip = db.add(you, yours, "Dip").await;
    let your_exercise = db.log(you, yours).await.exercises[0].id;

    assert_eq!(sessions::log(&db.pool, you, mine).await.unwrap(), None);
    assert_eq!(
        sessions::unfinished(&db.pool, you)
            .await
            .unwrap()
            .map(|found| found.session.id),
        Some(yours)
    );
    assert!(!write!(db, sessions::start, you, mine, local(1)));
    assert_eq!(
        write!(db, sessions::finish, you, mine, local(1)),
        Finished::NotFound
    );
    assert!(!write!(db, sessions::delete, you, mine, NOW));
    assert_eq!(write!(db, session_exercises::add, you, mine, dip), None);
    assert_eq!(write!(db, session_exercises::add, you, yours, squat), None);
    assert!(!write!(db, session_exercises::swap, you, exercise, dip));
    assert!(!write!(
        db,
        session_exercises::swap,
        you, your_exercise, squat
    ));
    assert!(!write!(
        db,
        session_exercises::shift,
        you,
        exercise,
        Direction::Down
    ));
    assert!(!write!(db, session_exercises::remove, you, exercise));
    assert_eq!(write!(db, sets::add, you, exercise), None);
    assert_eq!(
        write!(db, sets::save, you, set, did(1, 1, 80), local(1)),
        None
    );
    assert_eq!(
        write!(db, sets::change_type, you, set, SetType::Backoff),
        None
    );
    let my_plan = db.planned(me, "Deadlift", &[Targets::EMPTY]).await;
    let your_plan = db.planned(you, "Deadlift", &[Targets::EMPTY]).await;
    assert_eq!(
        write!(db, session_exercises::add_planned, you, yours, my_plan),
        None
    );
    assert_eq!(
        write!(db, session_exercises::add_planned, you, mine, your_plan),
        None
    );
    assert!(!write!(db, exercises::is_in_use, you, squat));

    assert_eq!(db.log(me, mine).await, before);
}

#[tokio::test]
async fn the_list_has_the_unfinished_session_first_then_the_latest_start() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let older = db.finished(me, 0, 30).await;
    let newer = db.finished(me, 60, 90).await;
    let backdated = db.finished(me, -60, 120).await;
    let unfinished = db.session(me).await;

    assert_eq!(db.listed(me).await, [unfinished, newer, older, backdated]);
    let summaries = sessions::list(&db.pool, me).await.unwrap();
    assert_eq!(summaries[1].filled_in, 1);
    assert_eq!(
        summaries[1].session.status,
        Status::Finished {
            started: local(60),
            ended: local(90)
        }
    );
}

#[tokio::test]
async fn deleted_sessions_leave_the_list() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let kept = db.finished(me, 0, 30).await;
    let deleted = db.finished(me, 60, 90).await;
    let unfinished = db.session(me).await;

    write!(db, sessions::delete, me, deleted, NOW);
    write!(db, sessions::delete, me, unfinished, NOW);

    assert_eq!(db.listed(me).await, [kept]);
}

#[tokio::test]
async fn a_finished_sessions_times_change_but_never_end_before_the_start() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.finished(me, 0, 30).await;
    let unfinished = db.session(me).await;

    assert_eq!(
        write!(db, sessions::set_times, me, session, local(-10), local(45)),
        TimesChanged::Saved
    );
    assert_eq!(
        write!(db, sessions::set_times, me, session, local(50), local(49)),
        TimesChanged::EndBeforeStart
    );
    assert_eq!(
        write!(db, sessions::set_times, me, unfinished, local(0), local(1)),
        TimesChanged::NotFound
    );
    assert_eq!(
        db.log(me, session).await.session.status,
        Status::Finished {
            started: local(-10),
            ended: local(45)
        }
    );
    assert_eq!(
        db.log(me, unfinished).await.session.status,
        Status::NotStarted
    );
}

#[tokio::test]
async fn a_filled_in_set_can_be_backdated_and_an_empty_one_cant() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.session(me).await;
    db.add(me, session, "Squat").await;
    let exercise = db.log(me, session).await.exercises[0].id;
    write!(db, sets::add, me, exercise);
    let [filled, empty] = db.set_ids(me, session).await[..] else {
        panic!("two sets")
    };
    db.save(me, filled, did(100, 5, 80), local(0)).await;

    assert!(write!(db, sets::set_logged, me, filled, local(-90)));
    assert!(!write!(db, sets::set_logged, me, empty, local(-90)));

    let sets = &db.log(me, session).await.exercises[0].sets;
    assert_eq!(sets[0].logged, Some(local(-90)));
    assert_eq!(sets[1].logged, None);
}

#[tokio::test]
async fn a_set_first_filled_in_after_finishing_is_stamped_at_the_end() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.finished(me, 0, 30).await;
    let exercise = db.log(me, session).await.exercises[0].id;
    let added = write!(db, sets::add, me, exercise).unwrap();

    db.save(me, added, did(100, 3, 90), local(600)).await;

    let sets = &db.log(me, session).await.exercises[0].sets;
    assert_eq!(sets[1].logged, Some(local(30)));
}

#[tokio::test]
async fn sessions_are_purged_only_once_deleted_for_more_than_thirty_days() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let frozen = FrozenClock::at(NOW);
    let clock = Clock::Frozen(frozen.clone());
    let old = db.finished(me, 0, 30).await;
    let yours = db.finished(you, 0, 30).await;
    let kept = db.finished(me, 60, 90).await;
    let squat = db.log(me, old).await.exercises[0].exercise;
    write!(db, sessions::delete, me, old, clock.now());
    write!(db, sessions::delete, you, yours, clock.now());
    frozen.set(domain::clock::after(NOW, PURGE_AFTER));

    let at_the_boundary = session_rules::purge_cutoff(clock.now());
    assert_eq!(write!(db, sessions::purge, at_the_boundary), 0);
    assert_eq!(
        sessions::deleted_owner(&db.pool, old).await.unwrap(),
        Some(me)
    );

    frozen.set(Instant::from_unix_millis(clock.now().unix_millis() + 1));
    let just_past = session_rules::purge_cutoff(clock.now());
    assert_eq!(write!(db, sessions::purge, just_past), 2);

    assert_eq!(sessions::deleted_owner(&db.pool, old).await.unwrap(), None);
    assert_eq!(write!(db, sessions::restore, me, old), Restored::NotDeleted);
    assert_eq!(db.listed(me).await, [kept]);
    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Deleted,
        "nothing uses its Exercise any more"
    );
}

#[tokio::test]
async fn a_restored_session_is_back_as_it_was() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.finished(me, 0, 30).await;
    let before = db.log(me, session).await;
    write!(db, sessions::delete, me, session, NOW);

    assert_eq!(
        sessions::deleted_owner(&db.pool, session).await.unwrap(),
        Some(me)
    );
    assert_eq!(
        write!(db, sessions::restore, me, session),
        Restored::Restored
    );

    assert_eq!(db.log(me, session).await, before);
    assert_eq!(
        sessions::deleted_owner(&db.pool, session).await.unwrap(),
        None
    );
    assert_eq!(
        write!(db, sessions::restore, me, session),
        Restored::NotDeleted
    );
}

#[tokio::test]
async fn restoring_a_second_unfinished_session_is_refused() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let deleted = db.session(me).await;
    write!(db, sessions::delete, me, deleted, NOW);
    let current = db.session(me).await;

    assert_eq!(
        write!(db, sessions::restore, me, deleted),
        Restored::AlreadyUnfinished(current)
    );

    assert_eq!(db.listed(me).await, [current]);
    write!(db, sessions::delete, me, current, NOW);
    assert_eq!(
        write!(db, sessions::restore, me, deleted),
        Restored::Restored
    );
    assert_eq!(db.listed(me).await, [deleted]);
}

#[tokio::test]
async fn another_user_cant_list_retime_backdate_or_restore_a_session() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let mine = db.finished(me, 0, 30).await;
    let deleted = db.finished(me, 60, 90).await;
    write!(db, sessions::delete, me, deleted, NOW);
    let set = db.set_ids(me, mine).await[0];
    let before = db.log(me, mine).await;

    assert_eq!(db.listed(you).await, []);
    assert_eq!(
        write!(db, sessions::set_times, you, mine, local(0), local(1)),
        TimesChanged::NotFound
    );
    assert!(!write!(db, sets::set_logged, you, set, local(-5)));
    assert_eq!(
        write!(db, sessions::restore, you, deleted),
        Restored::NotDeleted
    );

    assert_eq!(db.log(me, mine).await, before);
    assert_eq!(db.listed(me).await, [mine]);
}

#[tokio::test]
async fn a_deleted_sessions_times_and_sets_cant_change() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let session = db.finished(me, 0, 30).await;
    let set = db.set_ids(me, session).await[0];
    write!(db, sessions::delete, me, session, NOW);

    assert_eq!(
        write!(db, sessions::set_times, me, session, local(0), local(1)),
        TimesChanged::NotFound
    );
    assert!(!write!(db, sets::set_logged, me, set, local(-5)));
    write!(db, sessions::restore, me, session);
    assert_eq!(
        db.log(me, session).await.exercises[0].sets[0].logged,
        Some(local(0))
    );
}
