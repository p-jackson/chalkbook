//! Invites: single-use codes the admin mints, needed to sign up. Not owned by
//! any user, so nothing here takes a `UserId` to filter on. Only the code's
//! SHA-256 [`CodeHash`] is stored.

use domain::{
    invite::CodeHash,
    model::{Instant, UserId},
};

use crate::{Error, Pool, WriteTx};

/// An invite's row id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InviteId(i64);

/// Stores a new, unused invite.
pub async fn create(
    tx: &mut WriteTx,
    code: &CodeHash,
    created_at: Instant,
    expires_at: Instant,
) -> Result<InviteId, Error> {
    let code = code.as_bytes().as_slice();
    let created_at = created_at.unix_millis();
    let expires_at = expires_at.unix_millis();
    let id = sqlx::query_scalar!(
        r#"INSERT INTO invites (code_hash, created_at, expires_at) VALUES (?, ?, ?)
        RETURNING id AS "id!: i64""#,
        code,
        created_at,
        expires_at,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(InviteId(id))
}

/// The invite with this code, if it's unused and unexpired at `now`. Wrong,
/// used and expired codes are all just `None`.
pub async fn find_usable(
    tx: &mut WriteTx,
    code: &CodeHash,
    now: Instant,
) -> Result<Option<InviteId>, Error> {
    let code = code.as_bytes().as_slice();
    let now = now.unix_millis();
    let id = sqlx::query_scalar!(
        r#"SELECT id AS "id!: i64" FROM invites
        WHERE code_hash = ? AND used_at IS NULL AND expires_at > ?"#,
        code,
        now,
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(id.map(InviteId))
}

/// Whether the invite with this code is unused and unexpired at `now`: the
/// read-only check for showing a form's errors. Using it up still goes through
/// [`find_usable`] in the write transaction.
pub async fn is_usable(pool: &Pool, code: &CodeHash, now: Instant) -> Result<bool, Error> {
    let code = code.as_bytes().as_slice();
    let now = now.unix_millis();
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
            SELECT 1 FROM invites WHERE code_hash = ? AND used_at IS NULL AND expires_at > ?
        ) AS "usable!: bool""#,
        code,
        now,
    )
    .fetch_one(pool)
    .await
}

/// Marks `invite` used by `user`. Returns false, changing nothing, if it was
/// already used.
pub async fn use_up(
    tx: &mut WriteTx,
    invite: InviteId,
    user: UserId,
    now: Instant,
) -> Result<bool, Error> {
    let now = now.unix_millis();
    let user = user.get();
    let result = sqlx::query!(
        "UPDATE invites SET used_at = ?, used_by_user_id = ? WHERE id = ? AND used_at IS NULL",
        now,
        user,
        invite.0,
    )
    .execute(tx.conn())
    .await?;
    Ok(result.rows_affected() == 1)
}
