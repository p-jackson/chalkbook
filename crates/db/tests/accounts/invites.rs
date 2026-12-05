//! `db::invites`. Invites belong to no user, so there's no cross-user case.

use crate::support::{NOW, TestDb, days_from_now};
use db::invites;
use domain::invite::{CodeHash, InviteCode};

fn code(text: &str) -> CodeHash {
    InviteCode::parse(text).unwrap().hash()
}

#[tokio::test]
async fn a_new_invite_is_usable_until_it_expires() {
    let db = TestDb::new().await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let id = invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();

    for (now, usable) in [
        (NOW, true),
        (days_from_now(13), true),
        (days_from_now(14), false),
        (days_from_now(15), false),
    ] {
        let found = invites::find_usable(&mut tx, &code("ABCD2345"), now)
            .await
            .unwrap();
        assert_eq!(found, usable.then_some(id), "{now:?}");
    }
}

#[tokio::test]
async fn is_usable_agrees_with_find_usable() {
    let db = TestDb::new().await;
    let user = db.user("me@example.com").await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();
    let spent = invites::create(&mut tx, &code("BBBB2345"), NOW, days_from_now(14))
        .await
        .unwrap();
    invites::use_up(&mut tx, spent, user, NOW).await.unwrap();
    tx.commit().await.unwrap();

    for (text, now, usable) in [
        ("ABCD2345", NOW, true),
        ("ABCD2345", days_from_now(14), false),
        ("BBBB2345", NOW, false),
        ("CCCC2345", NOW, false),
    ] {
        assert_eq!(
            invites::is_usable(&db.pool, &code(text), now)
                .await
                .unwrap(),
            usable,
            "{text} {now:?}"
        );
    }
}

#[tokio::test]
async fn a_wrong_code_finds_nothing() {
    let db = TestDb::new().await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();

    let found = invites::find_usable(&mut tx, &code("ABCD2346"), NOW)
        .await
        .unwrap();

    assert_eq!(found, None);
}

#[tokio::test]
async fn an_invite_can_be_used_once() {
    let db = TestDb::new().await;
    let user = db.user("me@example.com").await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let id = invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();

    assert!(invites::use_up(&mut tx, id, user, NOW).await.unwrap());
    assert!(!invites::use_up(&mut tx, id, user, NOW).await.unwrap());
    let found = invites::find_usable(&mut tx, &code("ABCD2345"), NOW)
        .await
        .unwrap();
    assert_eq!(found, None);
}

#[tokio::test]
async fn codes_are_unique() {
    let db = TestDb::new().await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();

    let again = invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14)).await;

    assert!(again.is_err());
}

#[tokio::test]
async fn deleting_the_user_who_used_an_invite_leaves_it_used() {
    let db = TestDb::new().await;
    let user = db.user("me@example.com").await;
    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let id = invites::create(&mut tx, &code("ABCD2345"), NOW, days_from_now(14))
        .await
        .unwrap();
    invites::use_up(&mut tx, id, user, NOW).await.unwrap();
    tx.commit().await.unwrap();

    db.delete_user(user).await;

    let mut tx = db::write_tx(&db.pool).await.unwrap();
    let found = invites::find_usable(&mut tx, &code("ABCD2345"), NOW)
        .await
        .unwrap();
    assert_eq!(found, None);
}
