use crate::support::{NOW, TestDb, WELL_FORMED_PASSWORD_HASH};
use db::{
    exercises::NewExercise,
    sessions::NewSession,
    users::{self, Credentials, NewUser},
    workouts::NewWorkout,
};
use domain::{
    account::Email, exercise::ExerciseName, login::TokenHash, model::UserId, planned_set::Targets,
    workout::WorkoutName,
};

const NEW_PASSWORD_HASH: &str = "$argon2id$v=19$m=8,t=1,p=1$bmV3c2FsdA$bmV3aGFzaG5ld2hhc2g";

fn email(text: &str) -> Email {
    Email::parse(text).unwrap()
}

#[tokio::test]
async fn a_created_user_can_be_found_by_email() {
    let db = TestDb::new().await;

    let user = db.user("me+gym@example.com").await;

    let found = users::credentials(&db.pool, &email("ME+Gym@Example.com"))
        .await
        .unwrap();
    assert_eq!(
        found,
        Some(Credentials {
            user,
            password_hash: WELL_FORMED_PASSWORD_HASH.to_owned()
        })
    );
    assert_eq!(
        users::credentials(&db.pool, &email("me@example.com"))
            .await
            .unwrap(),
        None,
        "a + tag makes a different address"
    );
}

#[tokio::test]
async fn a_taken_email_is_reported_and_the_transaction_carries_on() {
    let db = TestDb::new().await;
    db.user("me@example.com").await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let taken = users::create(
        &mut tx,
        &email("Me@Example.com"),
        WELL_FORMED_PASSWORD_HASH,
        NOW,
    )
    .await
    .unwrap();
    let other = users::create(
        &mut tx,
        &email("you@example.com"),
        WELL_FORMED_PASSWORD_HASH,
        NOW,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(taken, NewUser::EmailTaken);
    assert!(matches!(other, NewUser::Created(_)));
    assert!(
        users::credentials(&db.pool, &email("you@example.com"))
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn unknown_emails_have_no_credentials() {
    let db = TestDb::new().await;
    db.user("me@example.com").await;

    let found = users::credentials(&db.pool, &email("nobody@example.com"))
        .await
        .unwrap();

    assert_eq!(found, None);
}

#[tokio::test]
async fn each_user_sees_only_their_own_email() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;

    assert_eq!(
        users::email(&db.pool, me).await.unwrap().as_deref(),
        Some("me@example.com")
    );
    assert_eq!(
        users::email(&db.pool, you).await.unwrap().as_deref(),
        Some("you@example.com")
    );
}

#[tokio::test]
async fn a_rolled_back_user_is_not_created() {
    let db = TestDb::new().await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    users::create(
        &mut tx,
        &email("me@example.com"),
        WELL_FORMED_PASSWORD_HASH,
        NOW,
    )
    .await
    .unwrap();
    tx.rollback().await.unwrap();

    assert_eq!(
        users::credentials(&db.pool, &email("me@example.com"))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn setting_a_password_changes_only_that_users() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let changed = users::set_password(&mut tx, me, NEW_PASSWORD_HASH)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert!(changed);
    for (address, user, password_hash) in [
        ("me@example.com", me, NEW_PASSWORD_HASH),
        ("you@example.com", you, WELL_FORMED_PASSWORD_HASH),
    ] {
        assert_eq!(
            users::credentials(&db.pool, &email(address)).await.unwrap(),
            Some(Credentials {
                user,
                password_hash: password_hash.to_owned()
            })
        );
    }
}

#[tokio::test]
async fn a_missing_users_password_cant_be_set() {
    let db = TestDb::new().await;
    let gone = db.user("me@example.com").await;
    db.delete_user(gone).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let changed = users::set_password(&mut tx, gone, NEW_PASSWORD_HASH)
        .await
        .unwrap();

    assert!(!changed);
}

#[tokio::test]
async fn each_user_has_their_own_password_hash() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    users::set_password(&mut tx, me, NEW_PASSWORD_HASH)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    for (user, expected) in [(me, NEW_PASSWORD_HASH), (you, WELL_FORMED_PASSWORD_HASH)] {
        assert_eq!(
            users::password_hash(&db.pool, user)
                .await
                .unwrap()
                .as_deref(),
            Some(expected)
        );
    }
    db.delete_user(me).await;
    assert_eq!(users::password_hash(&db.pool, me).await.unwrap(), None);
}

#[tokio::test]
async fn a_missing_user_cant_be_deleted() {
    let db = TestDb::new().await;
    let gone = db.user("me@example.com").await;
    db.delete_user(gone).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();

    assert!(!users::delete(&mut tx, gone).await.unwrap());
}

#[tokio::test]
async fn deleting_a_user_removes_every_row_they_own_and_nobody_elses() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    own_a_row_in_every_table(&db, me, 1).await;
    own_a_row_in_every_table(&db, you, 2).await;
    let tables = tables_with_an_owner(&db).await;
    assert!(tables.contains(&"logins".to_owned()), "{tables:?}");
    for table in &tables {
        assert_ne!(
            rows_owned(&db, table, me).await,
            0,
            "own_a_row_in_every_table doesn't cover `{table}`"
        );
    }

    db.delete_user(me).await;

    assert_eq!(users::email(&db.pool, me).await.unwrap(), None);
    assert!(users::email(&db.pool, you).await.unwrap().is_some());
    for table in &tables {
        assert_eq!(rows_owned(&db, table, me).await, 0, "{table}");
        assert_ne!(rows_owned(&db, table, you).await, 0, "{table}");
    }
}

async fn own_a_row_in_every_table(db: &TestDb, user: UserId, seed: u8) {
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    db::logins::create(&mut tx, user, &TokenHash::new([seed; 32]), NOW)
        .await
        .unwrap();
    let squat = ExerciseName::parse("Squat").unwrap();
    let NewExercise::Created(squat) = db::exercises::create(&mut tx, user, &squat, None)
        .await
        .unwrap()
    else {
        panic!("Squat is taken");
    };
    let day_1 = WorkoutName::parse("Day 1").unwrap();
    let NewWorkout::Created(day_1) = db::workouts::create(&mut tx, user, &day_1).await.unwrap()
    else {
        panic!("Day 1 is taken");
    };
    db::planned_exercises::add(&mut tx, user, day_1, squat, &[Targets::EMPTY])
        .await
        .unwrap();
    let NewSession::Created(session) = db::sessions::create(&mut tx, user, NOW).await.unwrap()
    else {
        panic!("a Session is unfinished");
    };
    db::session_exercises::add(&mut tx, user, session, squat)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn tables_with_an_owner(db: &TestDb) -> Vec<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "reads the schema, so tables added later are covered"
    )]
    sqlx::query_scalar(
        "SELECT tables.name FROM sqlite_schema AS tables, pragma_table_info(tables.name) AS columns
        WHERE tables.type = 'table' AND columns.name = 'user_id'",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap()
}

async fn rows_owned(db: &TestDb, table: &str, user: UserId) -> i64 {
    let count = format!("SELECT count(*) FROM {table} WHERE user_id = ?");
    #[expect(
        clippy::disallowed_methods,
        reason = "the table name comes from the schema"
    )]
    sqlx::query_scalar(sqlx::AssertSqlSafe(count))
        .bind(user.get())
        .fetch_one(&db.pool)
        .await
        .unwrap()
}
