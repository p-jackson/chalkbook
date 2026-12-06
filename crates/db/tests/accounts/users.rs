use crate::support::{NOW, TestDb, WELL_FORMED_PASSWORD_HASH};
use db::users::{self, Credentials, NewUser};
use domain::account::Email;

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
