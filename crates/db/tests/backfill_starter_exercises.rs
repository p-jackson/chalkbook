#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use db::exercises::{self, NewExercise};
use domain::{
    account::Email,
    exercise::{Exercise, ExerciseName},
    model::{ExerciseId, Instant, Kg, UserId},
};
use tempfile::TempDir;

const STARTER_LIST_DEPLOYED: Instant = Instant::from_unix_millis(1_796_639_280_000);
const JUST_BEFORE: Instant = Instant::from_unix_millis(1_796_639_279_999);

const BARBELL_STEP: Option<Kg> = Kg::from_grams(1_250);
const OWN_STEP: Option<Kg> = Kg::from_grams(2_500);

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

    async fn user_created_at(&self, email: &str, at: Instant) -> UserId {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let email = Email::parse(email).unwrap();
        let hash = "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNoaGFzaA";
        let created = db::users::create(&mut tx, &email, hash, at).await.unwrap();
        tx.commit().await.unwrap();
        match created {
            db::users::NewUser::Created(user) => user,
            db::users::NewUser::EmailTaken => panic!("{email} is taken"),
        }
    }

    async fn exercise(&self, user: UserId, name: &str, load_step: Option<Kg>) -> ExerciseId {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let name = ExerciseName::parse(name).unwrap();
        let created = exercises::create(&mut tx, user, &name, load_step)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        match created {
            NewExercise::Created(id) => id,
            NewExercise::NameTaken(holder) => panic!("{name:?} is taken by {holder:?}"),
        }
    }

    async fn archive(&self, user: UserId, exercise: ExerciseId) {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        assert!(
            exercises::archive(&mut tx, user, exercise, STARTER_LIST_DEPLOYED)
                .await
                .unwrap()
        );
        tx.commit().await.unwrap();
    }

    async fn backfill(&self) {
        #[expect(
            clippy::disallowed_methods,
            reason = "_sqlx_migrations is created at runtime, so it isn't in the offline metadata"
        )]
        let forgotten = sqlx::query("DELETE FROM _sqlx_migrations WHERE version = 20261208080000")
            .execute(&self.pool)
            .await
            .unwrap();
        assert_eq!(forgotten.rows_affected(), 1);
        db::migrate(&self.pool).await.unwrap();
    }

    async fn active(&self, user: UserId) -> Vec<Exercise> {
        exercises::active(&self.pool, user).await.unwrap()
    }

    async fn find(&self, user: UserId, exercise: ExerciseId) -> Exercise {
        exercises::find(&self.pool, user, exercise)
            .await
            .unwrap()
            .unwrap()
    }
}

#[tokio::test]
async fn only_accounts_older_than_the_starter_list_get_it() {
    let db = TestDb::new().await;
    let older = db.user_created_at("older@example.com", JUST_BEFORE).await;
    let newer = db
        .user_created_at("newer@example.com", STARTER_LIST_DEPLOYED)
        .await;

    db.backfill().await;

    let backfilled = db.active(older).await;
    assert_eq!(backfilled.len(), 32);
    for (name, load_step) in [
        ("Squat", BARBELL_STEP),
        ("Lateral Raise", Kg::from_grams(2_000)),
        ("Leg Press", Kg::from_grams(5_000)),
        ("Pull-Up", None),
    ] {
        let found = backfilled.iter().find(|exercise| exercise.name == name);
        assert_eq!(found.unwrap().load_step, load_step, "{name}");
    }
    assert_eq!(db.active(newer).await, []);
}

#[tokio::test]
async fn exercises_the_user_already_has_are_kept_and_only_gain_a_missing_load_step() {
    let db = TestDb::new().await;
    let me = db.user_created_at("me@example.com", JUST_BEFORE).await;
    let no_step = db.exercise(me, "bench press", None).await;
    let own_step = db.exercise(me, "Squat", OWN_STEP).await;
    let not_a_starter = db.exercise(me, "Bench", None).await;
    let archived = db.exercise(me, "Deadlift", None).await;
    db.archive(me, archived).await;

    db.backfill().await;

    let kept = |id, name: &str, load_step, archived| Exercise {
        id,
        name: name.to_owned(),
        load_step,
        archived,
    };
    assert_eq!(
        db.find(me, no_step).await,
        kept(no_step, "bench press", BARBELL_STEP, false)
    );
    assert_eq!(
        db.find(me, own_step).await,
        kept(own_step, "Squat", OWN_STEP, false)
    );
    assert_eq!(
        db.find(me, not_a_starter).await,
        kept(not_a_starter, "Bench", None, false)
    );
    assert_eq!(
        db.find(me, archived).await,
        kept(archived, "Deadlift", BARBELL_STEP, true)
    );
    assert_eq!(db.active(me).await.len(), 32);
}
