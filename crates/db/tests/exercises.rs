#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use db::exercises::{self, NewExercise, Removed, Updated};
use domain::{
    account::Email,
    exercise::{Exercise, ExerciseName},
    model::{ExerciseId, Instant, Kg, UserId},
};
use tempfile::TempDir;

const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

const BARBELL_STEP: Option<Kg> = Kg::from_grams(1_250);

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
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let email = Email::parse(email).unwrap();
        let hash = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNoaGFzaA";
        let created = db::users::create(&mut tx, &email, hash, NOW).await.unwrap();
        tx.commit().await.unwrap();
        match created {
            db::users::NewUser::Created(user) => user,
            db::users::NewUser::EmailTaken => panic!("{email} is taken"),
        }
    }

    async fn create(&self, user: UserId, text: &str, load_step: Option<Kg>) -> NewExercise {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let created = exercises::create(&mut tx, user, &name(text), load_step)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        created
    }

    async fn exercise(&self, user: UserId, text: &str) -> ExerciseId {
        match self.create(user, text, BARBELL_STEP).await {
            NewExercise::Created(id) => id,
            NewExercise::NameTaken(holder) => panic!("{text} is taken by {holder:?}"),
        }
    }

    async fn update(
        &self,
        user: UserId,
        exercise: ExerciseId,
        text: &str,
        load_step: Option<Kg>,
    ) -> Updated {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let updated = exercises::update(&mut tx, user, exercise, &name(text), load_step)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        updated
    }

    async fn archive(&self, user: UserId, exercise: ExerciseId) -> bool {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let archived = exercises::archive(&mut tx, user, exercise, NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        archived
    }

    async fn unarchive(&self, user: UserId, exercise: ExerciseId) -> bool {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let unarchived = exercises::unarchive(&mut tx, user, exercise).await.unwrap();
        tx.commit().await.unwrap();
        unarchived
    }

    async fn remove(&self, user: UserId, exercise: ExerciseId) -> Removed {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let removed = exercises::remove(&mut tx, user, exercise, NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        removed
    }

    async fn find(&self, user: UserId, exercise: ExerciseId) -> Option<Exercise> {
        exercises::find(&self.pool, user, exercise).await.unwrap()
    }

    async fn active_names(&self, user: UserId) -> Vec<String> {
        names(exercises::active(&self.pool, user).await.unwrap())
    }

    async fn archived_names(&self, user: UserId) -> Vec<String> {
        names(exercises::archived(&self.pool, user).await.unwrap())
    }
}

fn name(text: &str) -> ExerciseName {
    ExerciseName::parse(text).unwrap()
}

fn names(exercises: Vec<Exercise>) -> Vec<String> {
    exercises.into_iter().map(|found| found.name).collect()
}

#[tokio::test]
async fn a_created_exercise_can_be_found() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;

    let id = db.exercise(me, "Squat").await;

    assert_eq!(
        db.find(me, id).await,
        Some(Exercise {
            id,
            name: "Squat".to_owned(),
            load_step: BARBELL_STEP,
            archived: false,
        })
    );
}

#[tokio::test]
async fn exercises_are_listed_by_name_ignoring_case() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    for text in ["Squat", "bench press", "Deadlift"] {
        db.exercise(me, text).await;
    }

    assert_eq!(
        db.active_names(me).await,
        ["bench press", "Deadlift", "Squat"]
    );
}

#[tokio::test]
async fn a_name_is_taken_whatever_its_case_and_even_when_archived() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;

    let while_active = db.create(me, "sQUAT", None).await;
    db.archive(me, squat).await;
    let while_archived = db.create(me, "SQUAT", None).await;

    assert!(matches!(while_active, NewExercise::NameTaken(holder)
        if holder.id == squat && holder.name == "Squat" && !holder.archived));
    assert!(matches!(while_archived, NewExercise::NameTaken(holder)
        if holder.id == squat && holder.archived));
    assert_eq!(db.active_names(me).await, [""; 0]);
}

#[tokio::test]
async fn updating_changes_the_name_and_load_step() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;

    let updated = db.update(me, squat, "Paused Squat", None).await;

    assert_eq!(updated, Updated::Saved);
    let found = db.find(me, squat).await.unwrap();
    assert_eq!(found.name, "Paused Squat");
    assert_eq!(found.load_step, None);
}

#[tokio::test]
async fn an_exercise_can_change_the_case_of_its_own_name() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "squat").await;

    assert_eq!(
        db.update(me, squat, "Squat", BARBELL_STEP).await,
        Updated::Saved
    );
    assert_eq!(db.active_names(me).await, ["Squat"]);
}

#[tokio::test]
async fn renaming_to_a_taken_name_changes_nothing() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let deadlift = db.exercise(me, "Deadlift").await;

    let updated = db.update(me, deadlift, "squat", None).await;

    assert!(matches!(updated, Updated::NameTaken(holder) if holder.id == squat));
    let found = db.find(me, deadlift).await.unwrap();
    assert_eq!(found.name, "Deadlift");
    assert_eq!(found.load_step, BARBELL_STEP);
}

#[tokio::test]
async fn archiving_moves_an_exercise_out_of_the_list_and_unarchiving_puts_it_back() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    db.exercise(me, "Deadlift").await;

    assert!(db.archive(me, squat).await);
    assert_eq!(db.active_names(me).await, ["Deadlift"]);
    assert_eq!(db.archived_names(me).await, ["Squat"]);
    assert!(db.find(me, squat).await.unwrap().archived);

    assert!(db.unarchive(me, squat).await);
    assert_eq!(db.active_names(me).await, ["Deadlift", "Squat"]);
    assert_eq!(db.archived_names(me).await, [""; 0]);
}

#[tokio::test]
async fn removing_an_unused_exercise_deletes_it_and_frees_its_name() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let squat = db.exercise(me, "Squat").await;

    assert_eq!(db.remove(me, squat).await, Removed::Deleted);

    assert_eq!(db.find(me, squat).await, None);
    assert_eq!(db.remove(me, squat).await, Removed::NotFound);
    assert_ne!(
        db.exercise(me, "Squat").await,
        squat,
        "ids are never reused"
    );
}

#[tokio::test]
async fn another_user_cant_see_or_change_an_exercise() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let squat = db.exercise(me, "Squat").await;
    let archived = db.exercise(me, "Deadlift").await;
    db.archive(me, archived).await;

    assert_eq!(db.find(you, squat).await, None);
    assert_eq!(db.active_names(you).await, [""; 0]);
    assert_eq!(db.archived_names(you).await, [""; 0]);
    assert_eq!(
        db.update(you, squat, "Mine now", None).await,
        Updated::NotFound
    );
    assert!(!db.archive(you, squat).await);
    assert!(!db.unarchive(you, archived).await);
    assert_eq!(db.remove(you, squat).await, Removed::NotFound);

    assert_eq!(db.active_names(me).await, ["Squat"]);
    assert_eq!(db.archived_names(me).await, ["Deadlift"]);
}

#[tokio::test]
async fn two_users_can_each_have_the_same_name() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;

    db.exercise(me, "Squat").await;
    db.exercise(you, "Squat").await;

    assert_eq!(db.active_names(me).await, ["Squat"]);
    assert_eq!(db.active_names(you).await, ["Squat"]);
}
