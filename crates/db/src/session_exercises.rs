use domain::{
    model::{ExerciseId, SessionExerciseId, SessionId, SetId, UserId},
    workout::Direction,
};

use crate::{Error, WriteTx, sets};

/// What [`add`] made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub session_exercise: SessionExerciseId,
    /// Its one Set.
    pub set: SetId,
}

/// Adds an Exercise to the end of a Session with one empty Set and no targets,
/// as an ad hoc addition. Returns `None`, adding nothing, unless the user has
/// both and the Exercise isn't archived.
pub async fn add(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
    exercise: ExerciseId,
) -> Result<Option<Added>, Error> {
    let (user_id, session, exercise) = (user.get(), session.get(), exercise.get());
    let id = sqlx::query_scalar!(
        r#"INSERT INTO session_exercises (user_id, session_id, exercise_id, position)
        SELECT sessions.user_id, sessions.id, exercises.id, (
            SELECT coalesce(max(position), 0) + 1 FROM session_exercises
            WHERE session_id = sessions.id
        )
        FROM sessions JOIN exercises ON exercises.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.id = ? AND sessions.deleted_at IS NULL
            AND exercises.id = ? AND exercises.archived_at IS NULL
        RETURNING id AS "id!: i64""#,
        user_id,
        session,
        exercise,
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some(id) = id.map(SessionExerciseId::new) else {
        return Ok(None);
    };
    Ok(sets::add(tx, user, id).await?.map(|set| Added {
        session_exercise: id,
        set,
    }))
}

/// Changes which Exercise a Session Exercise is, keeping its Sets. It no longer
/// follows its Planned Exercise. Returns whether the user has both and the new
/// Exercise isn't archived.
pub async fn swap(
    tx: &mut WriteTx,
    user: UserId,
    session_exercise: SessionExerciseId,
    exercise: ExerciseId,
) -> Result<bool, Error> {
    let (user, id, exercise) = (user.get(), session_exercise.get(), exercise.get());
    let swapped = sqlx::query!(
        "UPDATE session_exercises
        SET planned_exercise_id = CASE WHEN exercise_id = ?1 THEN planned_exercise_id END,
            exercise_id = ?1
        WHERE user_id = ?2 AND id = ?3
            AND EXISTS (
                SELECT 1 FROM exercises
                WHERE exercises.id = ?1 AND exercises.user_id = ?2
                    AND exercises.archived_at IS NULL
            )
            AND EXISTS (
                SELECT 1 FROM sessions
                WHERE sessions.id = session_exercises.session_id AND sessions.user_id = ?2
                    AND sessions.deleted_at IS NULL
            )",
        exercise,
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(swapped.rows_affected() == 1)
}

/// Moves a Session Exercise one place within its Session. At the end it's
/// already at, nothing changes. Returns whether the user has it.
pub async fn shift(
    tx: &mut WriteTx,
    user: UserId,
    session_exercise: SessionExerciseId,
    direction: Direction,
) -> Result<bool, Error> {
    let (user, id) = (user.get(), session_exercise.get());
    let Some(moving) = sqlx::query!(
        "SELECT se.session_id, se.position FROM session_exercises AS se
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        WHERE se.user_id = ? AND se.id = ? AND sessions.deleted_at IS NULL",
        user,
        id,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(false);
    };
    let sign = crate::position_sign(direction);
    let neighbour = sqlx::query!(
        r#"SELECT id AS "id!", position FROM session_exercises
        WHERE user_id = ?1 AND session_id = ?2 AND position * ?3 > ?4 * ?3
        ORDER BY position * ?3 LIMIT 1"#,
        user,
        moving.session_id,
        sign,
        moving.position,
    )
    .fetch_optional(tx.conn())
    .await?;
    if let Some(neighbour) = neighbour {
        set_position(tx, user, id, -moving.position).await?;
        set_position(tx, user, neighbour.id, moving.position).await?;
        set_position(tx, user, id, neighbour.position).await?;
    }
    Ok(true)
}

/// Removes a Session Exercise and its Sets from its Session. Returns whether
/// the user had it.
pub async fn remove(
    tx: &mut WriteTx,
    user: UserId,
    session_exercise: SessionExerciseId,
) -> Result<bool, Error> {
    let (user, id) = (user.get(), session_exercise.get());
    let removed = sqlx::query!(
        "DELETE FROM session_exercises
        WHERE user_id = ?1 AND id = ?2 AND EXISTS (
            SELECT 1 FROM sessions
            WHERE sessions.id = session_exercises.session_id AND sessions.user_id = ?1
                AND sessions.deleted_at IS NULL
        )",
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(removed.rows_affected() == 1)
}

async fn set_position(tx: &mut WriteTx, user: i64, id: i64, position: i64) -> Result<(), Error> {
    sqlx::query!(
        "UPDATE session_exercises SET position = ? WHERE user_id = ? AND id = ?",
        position,
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}
