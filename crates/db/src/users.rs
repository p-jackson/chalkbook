use domain::{account::Email, model::Instant, model::UserId};

use crate::{Error, Pool, WriteTx};

/// The result of [`create`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewUser {
    Created(UserId),
    /// Another user already has that email, in any case.
    EmailTaken,
}

/// Creates a user with an Argon2id `password_hash`. An email that's already
/// registered isn't an error but [`NewUser::EmailTaken`], and leaves `tx`
/// usable.
pub async fn create(
    tx: &mut WriteTx,
    email: &Email,
    password_hash: &str,
    now: Instant,
) -> Result<NewUser, Error> {
    let email = email.as_str();
    let created_at = now.unix_millis();
    let inserted = sqlx::query_scalar!(
        r#"INSERT INTO users (email, password_hash, created_at) VALUES (?, ?, ?)
        RETURNING id AS "id!: i64""#,
        email,
        password_hash,
        created_at,
    )
    .fetch_one(tx.conn())
    .await;
    match inserted {
        Ok(id) => Ok(NewUser::Created(UserId::new(id))),
        Err(Error::Database(error)) if error.is_unique_violation() => Ok(NewUser::EmailTaken),
        Err(error) => Err(error),
    }
}

/// What logging in checks a password against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credentials {
    pub user: UserId,
    /// The Argon2id PHC string.
    pub password_hash: String,
}

/// The credentials of the user with `email`, if there is one. The one query
/// that finds a user by something other than their id, since it runs before
/// anyone is logged in.
pub async fn credentials(pool: &Pool, email: &Email) -> Result<Option<Credentials>, Error> {
    let email = email.as_str();
    let row = sqlx::query!(
        r#"SELECT id AS "id!: i64", password_hash FROM users WHERE email = ? COLLATE NOCASE"#,
        email,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| Credentials {
        user: UserId::new(row.id),
        password_hash: row.password_hash,
    }))
}

/// The Argon2id PHC string of `user`'s password, for checking it again before
/// changing it.
pub async fn password_hash(pool: &Pool, user: UserId) -> Result<Option<String>, Error> {
    let user = user.get();
    sqlx::query_scalar!("SELECT password_hash FROM users WHERE id = ?", user)
        .fetch_optional(pool)
        .await
}

/// Replaces `user`'s password with an Argon2id `password_hash`. Their Logins
/// stay: the caller deletes them in the same transaction. Returns false if
/// there's no such user.
pub async fn set_password(
    tx: &mut WriteTx,
    user: UserId,
    password_hash: &str,
) -> Result<bool, Error> {
    let user = user.get();
    let result = sqlx::query!(
        "UPDATE users SET password_hash = ? WHERE id = ?",
        password_hash,
        user,
    )
    .execute(tx.conn())
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Deletes `user` and, by cascade, every row they own. The invite they used
/// stays used. Returns false if there's no such user.
pub async fn delete(tx: &mut WriteTx, user: UserId) -> Result<bool, Error> {
    let user = user.get();
    let result = sqlx::query!("DELETE FROM users WHERE id = ?", user)
        .execute(tx.conn())
        .await?;
    Ok(result.rows_affected() == 1)
}

/// The email `user` signed up with.
pub async fn email(pool: &Pool, user: UserId) -> Result<Option<String>, Error> {
    let user = user.get();
    sqlx::query_scalar!("SELECT email FROM users WHERE id = ?", user)
        .fetch_optional(pool)
        .await
}
