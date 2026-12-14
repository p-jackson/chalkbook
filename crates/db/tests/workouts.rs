#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::num::NonZeroU8;

use db::{
    exercises::{self, NewExercise, Removed},
    planned_exercises, planned_sets,
    workouts::{self, Deleted, NewWorkout, Renamed},
};
use domain::{
    account::Email,
    exercise::ExerciseName,
    model::{ExerciseId, Instant, PlannedExerciseId, PlannedSetId, Rpe, UserId, WorkoutId},
    planned_set::{RepRange, Targets},
    workout::{Direction, Plan, WorkoutName},
};
use tempfile::TempDir;

const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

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
        match write!(self, exercises::create, user, &name, None) {
            NewExercise::Created(id) => id,
            NewExercise::NameTaken(holder) => panic!("taken by {holder:?}"),
        }
    }

    async fn workout(&self, user: UserId, text: &str) -> WorkoutId {
        match write!(self, workouts::create, user, &name(text)) {
            NewWorkout::Created(id) => id,
            NewWorkout::NameTaken(holder) => panic!("taken by {holder}"),
        }
    }

    async fn planned(
        &self,
        user: UserId,
        workout: WorkoutId,
        exercise: &str,
        sets: &[Targets],
    ) -> PlannedExerciseId {
        let exercise = self.exercise(user, exercise).await;
        write!(self, planned_exercises::add, user, workout, exercise, sets).unwrap()
    }

    async fn plan(&self, user: UserId, workout: WorkoutId) -> Plan {
        workouts::plan(&self.pool, user, workout)
            .await
            .unwrap()
            .unwrap()
    }

    async fn exercise_names(&self, user: UserId, workout: WorkoutId) -> Vec<String> {
        let plan = self.plan(user, workout).await;
        plan.exercises.into_iter().map(|found| found.name).collect()
    }

    async fn sets(&self, user: UserId, workout: WorkoutId) -> Vec<(PlannedSetId, Targets)> {
        let plan = self.plan(user, workout).await;
        let sets = plan.exercises.into_iter().flat_map(|found| found.sets);
        sets.map(|set| (set.id, set.targets)).collect()
    }

    async fn targets(&self, user: UserId, workout: WorkoutId) -> Vec<Targets> {
        let sets = self.sets(user, workout).await;
        sets.into_iter().map(|(_, targets)| targets).collect()
    }

    async fn names(&self, user: UserId) -> Vec<String> {
        let active = workouts::active(&self.pool, user).await.unwrap();
        active.into_iter().map(|workout| workout.name).collect()
    }

    async fn archived_names(&self, user: UserId) -> Vec<String> {
        let archived = workouts::archived(&self.pool, user).await.unwrap();
        archived.into_iter().map(|workout| workout.name).collect()
    }

    async fn next(&self, user: UserId, workout: WorkoutId) -> Option<WorkoutId> {
        self.plan(user, workout)
            .await
            .workout
            .next
            .map(|next| next.id)
    }
}

fn name(text: &str) -> WorkoutName {
    WorkoutName::parse(text).unwrap()
}

fn reps(from: u8, to: u8) -> RepRange {
    RepRange::new(NonZeroU8::new(from), NonZeroU8::new(to)).unwrap()
}

fn straight(count: u8) -> Targets {
    Targets::Straight {
        reps: reps(count, count),
        rpe: None,
    }
}

fn one_of_each_type() -> [Targets; 4] {
    let rpe = Rpe::from_tenths(85);
    [
        Targets::Straight {
            reps: reps(1, 3),
            rpe,
        },
        Targets::Backoff {
            reps: reps(4, 6),
            rpe,
            percent: NonZeroU8::new(85),
        },
        Targets::MyoRep {
            reps: reps(12, 0),
            rpe,
            mini_reps: NonZeroU8::new(5),
            mini_count: NonZeroU8::new(4),
        },
        Targets::ToFailure { reps: reps(0, 15) },
    ]
}

#[tokio::test]
async fn a_new_workout_is_empty_and_has_no_next() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;

    let id = db.workout(me, "Day 1").await;

    let plan = db.plan(me, id).await;
    assert_eq!(plan.workout.name, "Day 1");
    assert_eq!(plan.workout.next, None);
    assert_eq!(plan.exercises, []);
}

#[tokio::test]
async fn workouts_are_listed_by_name_ignoring_case() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    for text in ["Legs", "arms", "Back"] {
        db.workout(me, text).await;
    }

    assert_eq!(db.names(me).await, ["arms", "Back", "Legs"]);
}

#[tokio::test]
async fn a_name_is_taken_whatever_its_case_but_only_for_its_user() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let arms = db.workout(me, "Arms").await;
    let legs = db.workout(me, "Legs").await;
    let taken = "Arms".to_owned();

    assert_eq!(
        write!(db, workouts::create, me, &name("aRMS")),
        NewWorkout::NameTaken(taken.clone())
    );
    assert_eq!(
        write!(db, workouts::rename, me, legs, &name("arms")),
        Renamed::NameTaken(taken)
    );
    assert_eq!(
        write!(db, workouts::rename, me, arms, &name("ARMS")),
        Renamed::Saved
    );
    db.workout(you, "Arms").await;
    assert_eq!(db.names(me).await, ["ARMS", "Legs"]);
}

#[tokio::test]
async fn every_set_types_targets_are_stored() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let targets = one_of_each_type();

    db.planned(me, workout, "Squat", &targets).await;

    assert_eq!(db.targets(me, workout).await, targets);
}

#[tokio::test]
async fn a_planned_set_can_change_between_any_two_types() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    db.planned(me, workout, "Squat", &[Targets::EMPTY]).await;
    let (set, _) = db.sets(me, workout).await[0];

    for before in one_of_each_type() {
        for after in one_of_each_type() {
            assert!(write!(db, planned_sets::update, me, set, before));
            assert!(write!(db, planned_sets::update, me, set, after));
            assert_eq!(write!(db, planned_sets::targets, me, set), Some(after));
        }
    }
}

#[tokio::test]
async fn an_added_set_copies_the_last_or_starts_empty() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let squat = db.planned(me, workout, "Squat", &[]).await;

    write!(db, planned_sets::add_like_last, me, squat).unwrap();
    write!(db, planned_sets::add, me, squat, straight(5)).unwrap();
    write!(db, planned_sets::add_like_last, me, squat).unwrap();

    assert_eq!(
        db.targets(me, workout).await,
        [Targets::EMPTY, straight(5), straight(5)]
    );
}

#[tokio::test]
async fn a_duplicate_goes_right_after_its_original() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let sets = [straight(1), straight(2), straight(3), straight(4)];
    db.planned(me, workout, "Squat", &sets).await;
    let before = db.sets(me, workout).await;

    let copy = write!(db, planned_sets::duplicate, me, before[1].0).unwrap();

    let after = db.sets(me, workout).await;
    assert_eq!(after[2], (copy, straight(2)));
    let originals: Vec<_> = after.into_iter().filter(|(id, _)| *id != copy).collect();
    assert_eq!(originals, before);
}

#[tokio::test]
async fn exercises_move_one_place_and_stop_at_the_ends() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let a = db.planned(me, workout, "A", &[]).await;
    let gap = db.planned(me, workout, "Gap", &[]).await;
    db.planned(me, workout, "B", &[]).await;
    let c = db.planned(me, workout, "C", &[]).await;
    write!(db, planned_exercises::remove, me, gap);

    for (moved, direction, order) in [
        (a, Direction::Down, ["B", "A", "C"]),
        (a, Direction::Down, ["B", "C", "A"]),
        (a, Direction::Down, ["B", "C", "A"]),
        (c, Direction::Up, ["C", "B", "A"]),
        (c, Direction::Up, ["C", "B", "A"]),
    ] {
        assert!(write!(db, planned_exercises::shift, me, moved, direction));
        assert_eq!(db.exercise_names(me, workout).await, order);
    }
}

#[tokio::test]
async fn sets_move_one_place_within_their_planned_exercise() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    db.planned(me, workout, "Squat", &[straight(1), straight(2)])
        .await;
    db.planned(me, workout, "Bench", &[straight(3)]).await;
    let (first, _) = db.sets(me, workout).await[0];

    for order in [[2, 1, 3], [2, 1, 3]] {
        assert!(write!(db, planned_sets::shift, me, first, Direction::Down));
        assert_eq!(db.targets(me, workout).await, order.map(straight));
    }
    assert!(write!(db, planned_sets::shift, me, first, Direction::Up));
    assert_eq!(db.targets(me, workout).await, [1, 2, 3].map(straight));
}

#[tokio::test]
async fn deleting_a_set_leaves_the_others_in_order() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    db.planned(me, workout, "Squat", &[1, 2, 3].map(straight))
        .await;
    let (middle, _) = db.sets(me, workout).await[1];

    assert!(write!(db, planned_sets::delete, me, middle));

    assert!(!write!(db, planned_sets::delete, me, middle));
    assert_eq!(db.targets(me, workout).await, [1, 3].map(straight));
}

#[tokio::test]
async fn swapping_makes_a_new_planned_exercise_in_the_same_place_with_the_same_sets() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let squat = db.planned(me, workout, "Squat", &one_of_each_type()).await;
    db.planned(me, workout, "Bench", &[]).await;
    let deadlift = db.exercise(me, "Deadlift").await;

    let swapped = write!(db, planned_exercises::swap, me, squat, deadlift).unwrap();

    assert_ne!(swapped, squat);
    assert_eq!(db.exercise_names(me, workout).await, ["Deadlift", "Bench"]);
    assert_eq!(db.targets(me, workout).await, one_of_each_type());
    assert_eq!(
        write!(db, planned_exercises::swap, me, swapped, deadlift),
        Some(swapped),
        "swapping for the same Exercise keeps the Planned Exercise"
    );
}

#[tokio::test]
async fn an_archived_exercise_cant_be_planned() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let squat = db.planned(me, workout, "Squat", &[]).await;
    let archived = db.exercise(me, "Good Morning").await;
    write!(db, exercises::archive, me, archived, NOW);

    assert_eq!(
        write!(db, planned_exercises::add, me, workout, archived, &[]),
        None
    );
    assert_eq!(
        write!(db, planned_exercises::swap, me, squat, archived),
        None
    );
    assert_eq!(db.exercise_names(me, workout).await, ["Squat"]);
}

#[tokio::test]
async fn removing_a_planned_exercises_exercise_archives_it_until_nothing_plans_it() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let workout = db.workout(me, "Day 1").await;
    let planned = db.planned(me, workout, "Squat", &[]).await;
    let squat = db.plan(me, workout).await.exercises[0].exercise;

    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Archived
    );
    assert_eq!(db.exercise_names(me, workout).await, ["Squat"]);

    assert!(write!(db, planned_exercises::remove, me, planned));
    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Deleted
    );
}

#[tokio::test]
async fn next_can_be_another_workout_itself_or_none() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1").await;
    let two = db.workout(me, "Day 2").await;

    for next in [Some(two), Some(one), None] {
        assert!(write!(db, workouts::set_next, me, one, next));
        assert_eq!(db.next(me, one).await, next);
    }
    assert!(!write!(
        db,
        workouts::set_next,
        me,
        one,
        Some(WorkoutId::new(999))
    ));
}

#[tokio::test]
async fn deleting_a_workout_clears_pointers_to_it_and_frees_its_exercises() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1").await;
    let two = db.workout(me, "Day 2").await;
    db.planned(me, one, "Squat", &one_of_each_type()).await;
    let squat = db.plan(me, one).await.exercises[0].exercise;
    write!(db, workouts::set_next, me, one, Some(one));
    write!(db, workouts::set_next, me, two, Some(one));

    assert_eq!(write!(db, workouts::delete, me, one), Deleted::Deleted);

    assert_eq!(workouts::plan(&db.pool, me, one).await.unwrap(), None);
    assert_eq!(db.next(me, two).await, None);
    assert_eq!(
        write!(db, exercises::remove, me, squat, NOW),
        Removed::Deleted
    );
}

#[tokio::test]
async fn archiving_moves_a_workout_to_archived_and_clears_other_pointers_to_it() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1").await;
    let two = db.workout(me, "Day 2").await;
    let three = db.workout(me, "Day 3").await;
    db.planned(me, one, "Squat", &one_of_each_type()).await;
    let before = db.plan(me, one).await;
    write!(db, workouts::set_next, me, one, Some(one));
    write!(db, workouts::set_next, me, two, Some(one));
    write!(db, workouts::set_next, me, three, Some(two));

    assert!(write!(db, workouts::archive, me, one, NOW));

    assert_eq!(db.names(me).await, ["Day 2", "Day 3"]);
    assert_eq!(db.archived_names(me).await, ["Day 1"]);
    assert_eq!(db.next(me, two).await, None);
    assert_eq!(db.next(me, three).await, Some(two));
    assert_eq!(db.next(me, one).await, Some(one));
    let archived = db.plan(me, one).await;
    assert!(archived.workout.archived);
    assert_eq!(archived.exercises, before.exercises);
    assert!(!write!(db, workouts::set_next, me, two, Some(one)));

    assert!(write!(db, workouts::unarchive, me, one));

    assert_eq!(db.names(me).await, ["Day 1", "Day 2", "Day 3"]);
    assert_eq!(db.archived_names(me).await, [""; 0]);
    assert!(!db.plan(me, one).await.workout.archived);
    assert_eq!(db.next(me, two).await, None);
    assert!(write!(db, workouts::set_next, me, two, Some(one)));
}

#[tokio::test]
async fn an_archived_workouts_name_is_still_taken() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1").await;
    write!(db, workouts::archive, me, one, NOW);

    assert_eq!(
        write!(db, workouts::create, me, &name("day 1")),
        NewWorkout::NameTaken("Day 1".to_owned())
    );
}

#[tokio::test]
async fn deleting_a_user_deletes_their_linked_workouts() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let one = db.workout(me, "Day 1").await;
    let two = db.workout(me, "Day 2").await;
    db.planned(me, one, "Squat", &one_of_each_type()).await;
    write!(db, workouts::set_next, me, one, Some(two));
    write!(db, workouts::set_next, me, two, Some(one));

    assert!(write!(db, db::users::delete, me));

    assert_eq!(db.names(me).await, [""; 0]);
}

#[tokio::test]
async fn another_user_cant_see_or_change_a_workout() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let mine = db.workout(me, "Day 1").await;
    let planned = db.planned(me, mine, "Squat", &one_of_each_type()).await;
    db.planned(me, mine, "Bench", &[]).await;
    write!(db, workouts::set_next, me, mine, Some(mine));
    let before = db.plan(me, mine).await;
    let squat = before.exercises[0].exercise;
    let set = before.exercises[0].sets[0].id;
    let yours = db.workout(you, "Yours").await;
    let your_planned = db.planned(you, yours, "Dip", &[]).await;
    let dip = db.plan(you, yours).await.exercises[0].exercise;

    assert_eq!(workouts::plan(&db.pool, you, mine).await.unwrap(), None);
    assert_eq!(db.names(you).await, ["Yours"]);
    assert_eq!(
        write!(db, workouts::rename, you, mine, &name("Mine now")),
        Renamed::NotFound
    );
    assert!(!write!(db, workouts::set_next, you, mine, None));
    assert!(!write!(db, workouts::set_next, you, yours, Some(mine)));
    assert_eq!(write!(db, workouts::delete, you, mine), Deleted::NotFound);
    assert!(!write!(db, workouts::archive, you, mine, NOW));
    assert!(!write!(db, workouts::unarchive, you, mine));
    assert_eq!(
        workouts::archived(&db.pool, you)
            .await
            .unwrap()
            .into_iter()
            .map(|workout| workout.name)
            .collect::<Vec<_>>(),
        [""; 0]
    );
    assert_eq!(
        write!(db, planned_exercises::add, you, mine, dip, &[]),
        None
    );
    assert_eq!(
        write!(db, planned_exercises::add, you, yours, squat, &[]),
        None
    );
    assert_eq!(write!(db, planned_exercises::swap, you, planned, dip), None);
    assert_eq!(
        write!(db, planned_exercises::swap, you, your_planned, squat),
        None
    );
    assert!(!write!(
        db,
        planned_exercises::shift,
        you,
        planned,
        Direction::Down
    ));
    assert!(!write!(db, planned_exercises::remove, you, planned));
    assert_eq!(
        write!(db, planned_sets::add, you, planned, Targets::EMPTY),
        None
    );
    assert_eq!(write!(db, planned_sets::add_like_last, you, planned), None);
    assert_eq!(write!(db, planned_sets::targets, you, set), None);
    assert!(!write!(db, planned_sets::update, you, set, Targets::EMPTY));
    assert_eq!(write!(db, planned_sets::duplicate, you, set), None);
    assert!(!write!(db, planned_sets::shift, you, set, Direction::Down));
    assert!(!write!(db, planned_sets::delete, you, set));
    assert!(!write!(db, exercises::is_in_use, you, squat));

    assert_eq!(db.plan(me, mine).await, before);
}
