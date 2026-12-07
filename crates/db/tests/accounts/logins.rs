use crate::support::{NOW, TestDb, days_from_now};
use db::logins::{self, Login};
use domain::{
    login::TokenHash,
    model::{Instant, UserId},
};

const MINE: TokenHash = TokenHash::new([1; 32]);
const YOURS: TokenHash = TokenHash::new([2; 32]);

async fn log_in(db: &TestDb, user: UserId, token: &TokenHash, now: Instant) {
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    logins::create(&mut tx, user, token, now).await.unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn a_login_is_found_until_it_expires_thirty_days_later() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    log_in(&db, me, &MINE, NOW).await;

    let expected = Login {
        user: me,
        expires_at: days_from_now(30),
        extended_at: NOW,
    };
    for (now, found) in [
        (NOW, Some(expected)),
        (days_from_now(29), Some(expected)),
        (days_from_now(30), None),
    ] {
        assert_eq!(
            logins::find(&db.pool, &MINE, now).await.unwrap(),
            found,
            "{now:?}"
        );
    }
    assert_eq!(logins::find(&db.pool, &YOURS, NOW).await.unwrap(), None);
}

#[tokio::test]
async fn extending_a_login_pushes_its_expiry_forward() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    log_in(&db, me, &MINE, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let extended = logins::extend(&mut tx, me, &MINE, days_from_now(20))
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert!(extended);
    assert_eq!(
        logins::find(&db.pool, &MINE, days_from_now(45))
            .await
            .unwrap(),
        Some(Login {
            user: me,
            expires_at: days_from_now(50),
            extended_at: days_from_now(20),
        })
    );
}

#[tokio::test]
async fn an_expired_login_cant_be_extended() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    log_in(&db, me, &MINE, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let extended = logins::extend(&mut tx, me, &MINE, days_from_now(30))
        .await
        .unwrap();

    assert!(!extended);
}

#[tokio::test]
async fn another_user_cant_extend_or_delete_my_login() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    log_in(&db, me, &MINE, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let extended = logins::extend(&mut tx, you, &MINE, days_from_now(1))
        .await
        .unwrap();
    let deleted = logins::delete(&mut tx, you, &MINE).await.unwrap();
    tx.commit().await.unwrap();

    assert!(!extended);
    assert!(!deleted);
    assert_eq!(
        logins::find(&db.pool, &MINE, NOW).await.unwrap(),
        Some(Login {
            user: me,
            expires_at: days_from_now(30),
            extended_at: NOW,
        })
    );
}

#[tokio::test]
async fn deleting_a_login_logs_that_browser_out() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    log_in(&db, me, &MINE, NOW).await;
    log_in(&db, me, &YOURS, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let deleted = logins::delete(&mut tx, me, &MINE).await.unwrap();
    let again = logins::delete(&mut tx, me, &MINE).await.unwrap();
    tx.commit().await.unwrap();

    assert!(deleted);
    assert!(!again);
    assert_eq!(logins::find(&db.pool, &MINE, NOW).await.unwrap(), None);
    assert!(logins::find(&db.pool, &YOURS, NOW).await.unwrap().is_some());
}

#[tokio::test]
async fn deleting_expired_logins_touches_only_that_users_expired_ones() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let my_old = TokenHash::new([3; 32]);
    let your_old = TokenHash::new([4; 32]);
    log_in(&db, me, &my_old, days_from_now(-31)).await;
    log_in(&db, you, &your_old, days_from_now(-31)).await;
    log_in(&db, me, &MINE, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let deleted = logins::delete_expired(&mut tx, me, NOW).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(deleted, 1);
    assert!(logins::find(&db.pool, &MINE, NOW).await.unwrap().is_some());
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let yours_still_stored = logins::delete_expired(&mut tx, you, NOW).await.unwrap();
    assert_eq!(yours_still_stored, 1);
}

#[tokio::test]
async fn tokens_are_unique_across_users() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    log_in(&db, me, &MINE, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let again = logins::create(&mut tx, you, &MINE, NOW).await;

    assert!(again.is_err());
}

#[tokio::test]
async fn deleting_a_user_deletes_their_logins() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    log_in(&db, me, &MINE, NOW).await;
    log_in(&db, you, &YOURS, NOW).await;

    db.delete_user(me).await;

    assert_eq!(logins::find(&db.pool, &MINE, NOW).await.unwrap(), None);
    assert!(logins::find(&db.pool, &YOURS, NOW).await.unwrap().is_some());
}

#[tokio::test]
async fn deleting_all_logins_touches_only_that_users() {
    let db = TestDb::new().await;
    let me = db.user("me@example.com").await;
    let you = db.user("you@example.com").await;
    let my_other = TokenHash::new([3; 32]);
    log_in(&db, me, &MINE, NOW).await;
    log_in(&db, me, &my_other, NOW).await;
    log_in(&db, you, &YOURS, NOW).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let deleted = logins::delete_all(&mut tx, me).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(deleted, 2);
    assert_eq!(logins::find(&db.pool, &MINE, NOW).await.unwrap(), None);
    assert_eq!(logins::find(&db.pool, &my_other, NOW).await.unwrap(), None);
    assert!(logins::find(&db.pool, &YOURS, NOW).await.unwrap().is_some());
}
