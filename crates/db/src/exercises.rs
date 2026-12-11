use domain::{
    exercise::{Exercise, ExerciseName},
    model::{ExerciseId, Instant, Kg, UserId},
};

use crate::{Error, Pool, WriteTx};

struct Row {
    id: i64,
    name: String,
    load_step_g: Option<i64>,
    archived: bool,
}

impl From<Row> for Exercise {
    fn from(row: Row) -> Self {
        Self {
            id: ExerciseId::new(row.id),
            name: row.name,
            load_step: row.load_step_g.and_then(Kg::from_grams),
            archived: row.archived,
        }
    }
}

/// The user's Exercises that aren't archived, by name.
pub async fn active(pool: &Pool, user: UserId) -> Result<Vec<Exercise>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", name, load_step_g, archived_at IS NOT NULL AS "archived!: bool"
        FROM exercises WHERE user_id = ? AND archived_at IS NULL
        ORDER BY name COLLATE NOCASE"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Exercise::from).collect())
}

/// The user's archived Exercises, by name.
pub async fn archived(pool: &Pool, user: UserId) -> Result<Vec<Exercise>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", name, load_step_g, archived_at IS NOT NULL AS "archived!: bool"
        FROM exercises WHERE user_id = ? AND archived_at IS NOT NULL
        ORDER BY name COLLATE NOCASE"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Exercise::from).collect())
}

/// One of the user's Exercises, archived or not.
pub async fn find(
    pool: &Pool,
    user: UserId,
    exercise: ExerciseId,
) -> Result<Option<Exercise>, Error> {
    let user = user.get();
    let exercise = exercise.get();
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", name, load_step_g, archived_at IS NOT NULL AS "archived!: bool"
        FROM exercises WHERE user_id = ? AND id = ?"#,
        user,
        exercise,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(Exercise::from))
}

/// The result of [`create`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewExercise {
    Created(ExerciseId),
    /// The user already has this Exercise, maybe archived, with that name in
    /// some case.
    NameTaken(Exercise),
}

/// Adds an Exercise to the user's list. A taken name leaves `tx` usable.
pub async fn create(
    tx: &mut WriteTx,
    user: UserId,
    name: &ExerciseName,
    load_step: Option<Kg>,
) -> Result<NewExercise, Error> {
    if let Some(holder) = find_by_name(tx, user, name).await? {
        return Ok(NewExercise::NameTaken(holder));
    }
    let user = user.get();
    let name = name.as_str();
    let load_step = load_step.map(Kg::grams);
    let id = sqlx::query_scalar!(
        r#"INSERT INTO exercises (user_id, name, load_step_g) VALUES (?, ?, ?)
        RETURNING id AS "id!: i64""#,
        user,
        name,
        load_step,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(NewExercise::Created(ExerciseId::new(id)))
}

/// The result of [`update`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updated {
    Saved,
    /// Another of the user's Exercises, maybe archived, has that name in some
    /// case. Nothing changed.
    NameTaken(Exercise),
    /// The user has no such Exercise.
    NotFound,
}

/// Changes an Exercise's name and Load Step.
pub async fn update(
    tx: &mut WriteTx,
    user: UserId,
    exercise: ExerciseId,
    name: &ExerciseName,
    load_step: Option<Kg>,
) -> Result<Updated, Error> {
    if let Some(holder) = find_by_name(tx, user, name).await?
        && holder.id != exercise
    {
        return Ok(Updated::NameTaken(holder));
    }
    let user = user.get();
    let exercise = exercise.get();
    let name = name.as_str();
    let load_step = load_step.map(Kg::grams);
    let updated = sqlx::query!(
        "UPDATE exercises SET name = ?, load_step_g = ? WHERE user_id = ? AND id = ?",
        name,
        load_step,
        user,
        exercise,
    )
    .execute(tx.conn())
    .await?;
    Ok(if updated.rows_affected() == 1 {
        Updated::Saved
    } else {
        Updated::NotFound
    })
}

/// What [`remove`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removed {
    /// Nothing used it, so it's gone.
    Deleted,
    /// It [is in use](is_in_use), so it was archived.
    Archived,
    /// The user has no such Exercise.
    NotFound,
}

/// Deletes an Exercise nothing uses, and archives one that [is in
/// use](is_in_use).
pub async fn remove(
    tx: &mut WriteTx,
    user: UserId,
    exercise: ExerciseId,
    now: Instant,
) -> Result<Removed, Error> {
    let (done, removed) = if is_in_use(tx, user, exercise).await? {
        (archive(tx, user, exercise, now).await?, Removed::Archived)
    } else {
        (delete(tx, user, exercise).await?, Removed::Deleted)
    };
    Ok(if done { removed } else { Removed::NotFound })
}

/// Whether anything refers to the Exercise, so it can't be deleted: a Planned
/// Exercise in any of the user's Workouts, or a Session Exercise in any of their
/// Sessions, deleted ones included until they're purged.
pub async fn is_in_use(
    tx: &mut WriteTx,
    user: UserId,
    exercise: ExerciseId,
) -> Result<bool, Error> {
    let user = user.get();
    let exercise = exercise.get();
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
            SELECT 1 FROM planned_exercises WHERE exercise_id = ?1 AND user_id = ?2
        ) OR EXISTS (
            SELECT 1 FROM session_exercises WHERE exercise_id = ?1 AND user_id = ?2
        ) AS "in_use!: bool""#,
        exercise,
        user,
    )
    .fetch_one(tx.conn())
    .await
}

/// Archives an Exercise as of `now`. An archived one keeps its earlier time.
/// Returns whether the user has it.
pub async fn archive(
    tx: &mut WriteTx,
    user: UserId,
    exercise: ExerciseId,
    now: Instant,
) -> Result<bool, Error> {
    let user = user.get();
    let exercise = exercise.get();
    let now = now.unix_millis();
    let archived = sqlx::query!(
        "UPDATE exercises SET archived_at = coalesce(archived_at, ?) WHERE user_id = ? AND id = ?",
        now,
        user,
        exercise,
    )
    .execute(tx.conn())
    .await?;
    Ok(archived.rows_affected() == 1)
}

/// Puts an archived Exercise back in the list. Returns whether the user has it.
pub async fn unarchive(
    tx: &mut WriteTx,
    user: UserId,
    exercise: ExerciseId,
) -> Result<bool, Error> {
    let user = user.get();
    let exercise = exercise.get();
    let unarchived = sqlx::query!(
        "UPDATE exercises SET archived_at = NULL WHERE user_id = ? AND id = ?",
        user,
        exercise,
    )
    .execute(tx.conn())
    .await?;
    Ok(unarchived.rows_affected() == 1)
}

async fn delete(tx: &mut WriteTx, user: UserId, exercise: ExerciseId) -> Result<bool, Error> {
    let user = user.get();
    let exercise = exercise.get();
    let deleted = sqlx::query!(
        "DELETE FROM exercises WHERE user_id = ? AND id = ?",
        user,
        exercise,
    )
    .execute(tx.conn())
    .await?;
    Ok(deleted.rows_affected() == 1)
}

async fn find_by_name(
    tx: &mut WriteTx,
    user: UserId,
    name: &ExerciseName,
) -> Result<Option<Exercise>, Error> {
    let user = user.get();
    let name = name.as_str();
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", name, load_step_g, archived_at IS NOT NULL AS "archived!: bool"
        FROM exercises WHERE user_id = ? AND name = ? COLLATE NOCASE"#,
        user,
        name,
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(row.map(Exercise::from))
}
