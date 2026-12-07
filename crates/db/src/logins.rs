use domain::{
    login::{self, TokenHash},
    model::{Instant, UserId},
};

use crate::{Error, Pool, WriteTx};

/// A Login that hasn't expired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Login {
    pub user: UserId,
    pub expires_at: Instant,
    pub extended_at: Instant,
}

/// Records a new Login for `user`, lasting [`login::LOGIN_LIFETIME`] from `now`.
pub async fn create(
    tx: &mut WriteTx,
    user: UserId,
    token: &TokenHash,
    now: Instant,
) -> Result<(), Error> {
    let token = token.as_bytes().as_slice();
    let user = user.get();
    let expires_at = login::expires_at(now).unix_millis();
    let now = now.unix_millis();
    sqlx::query!(
        "INSERT INTO logins (token_hash, user_id, created_at, expires_at, extended_at)
        VALUES (?, ?, ?, ?, ?)",
        token,
        user,
        now,
        expires_at,
        now,
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// The Login with this token, unless it has expired by `now`. The lookup that
/// finds who's logged in, so the one query that doesn't start from a `UserId`.
pub async fn find(pool: &Pool, token: &TokenHash, now: Instant) -> Result<Option<Login>, Error> {
    let token = token.as_bytes().as_slice();
    let now = now.unix_millis();
    let row = sqlx::query!(
        "SELECT user_id, expires_at, extended_at FROM logins
        WHERE token_hash = ? AND expires_at > ?",
        token,
        now,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| Login {
        user: UserId::new(row.user_id),
        expires_at: Instant::from_unix_millis(row.expires_at),
        extended_at: Instant::from_unix_millis(row.extended_at),
    }))
}

/// Pushes `user`'s unexpired Login with this token forward to last
/// [`login::LOGIN_LIFETIME`] from `now`. Returns false, changing nothing, if
/// there's no such Login.
pub async fn extend(
    tx: &mut WriteTx,
    user: UserId,
    token: &TokenHash,
    now: Instant,
) -> Result<bool, Error> {
    let token = token.as_bytes().as_slice();
    let user = user.get();
    let expires_at = login::expires_at(now).unix_millis();
    let now = now.unix_millis();
    let result = sqlx::query!(
        "UPDATE logins SET expires_at = ?, extended_at = ?
        WHERE token_hash = ? AND user_id = ? AND expires_at > ?",
        expires_at,
        now,
        token,
        user,
        now,
    )
    .execute(tx.conn())
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Deletes `user`'s Login with this token: logging out. Returns false if
/// there was none.
pub async fn delete(tx: &mut WriteTx, user: UserId, token: &TokenHash) -> Result<bool, Error> {
    let token = token.as_bytes().as_slice();
    let user = user.get();
    let result = sqlx::query!(
        "DELETE FROM logins WHERE token_hash = ? AND user_id = ?",
        token,
        user,
    )
    .execute(tx.conn())
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Deletes `user`'s Logins that have expired by `now`. Runs when they log in.
/// Returns how many there were.
pub async fn delete_expired(tx: &mut WriteTx, user: UserId, now: Instant) -> Result<u64, Error> {
    let user = user.get();
    let now = now.unix_millis();
    let result = sqlx::query!(
        "DELETE FROM logins WHERE user_id = ? AND expires_at <= ?",
        user,
        now,
    )
    .execute(tx.conn())
    .await?;
    Ok(result.rows_affected())
}

/// Deletes every Login `user` has: logging them out everywhere. Returns how many
/// there were.
pub async fn delete_all(tx: &mut WriteTx, user: UserId) -> Result<u64, Error> {
    let user = user.get();
    let result = sqlx::query!("DELETE FROM logins WHERE user_id = ?", user)
        .execute(tx.conn())
        .await?;
    Ok(result.rows_affected())
}
