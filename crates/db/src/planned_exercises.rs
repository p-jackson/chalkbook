use domain::{
    model::{ExerciseId, PlannedExerciseId, UserId, WorkoutId},
    planned_set::Targets,
    workout::Direction,
};

use crate::{Error, WriteTx, planned_sets};

/// Adds an Exercise to the end of a Workout, with one Planned Set for each of
/// `sets`. Returns `None`, adding nothing, unless the user has both and the
/// Exercise isn't archived.
pub async fn add(
    tx: &mut WriteTx,
    user: UserId,
    workout: WorkoutId,
    exercise: ExerciseId,
    sets: &[Targets],
) -> Result<Option<PlannedExerciseId>, Error> {
    let (user_id, workout, exercise) = (user.get(), workout.get(), exercise.get());
    let id = sqlx::query_scalar!(
        r#"INSERT INTO planned_exercises (user_id, workout_id, exercise_id, position)
        SELECT workouts.user_id, workouts.id, exercises.id, (
            SELECT coalesce(max(position), 0) + 1 FROM planned_exercises
            WHERE workout_id = workouts.id
        )
        FROM workouts JOIN exercises ON exercises.user_id = workouts.user_id
        WHERE workouts.user_id = ? AND workouts.id = ? AND exercises.id = ?
            AND exercises.archived_at IS NULL
        RETURNING id AS "id!: i64""#,
        user_id,
        workout,
        exercise,
    )
    .fetch_optional(tx.conn())
    .await?;
    let Some(id) = id.map(PlannedExerciseId::new) else {
        return Ok(None);
    };
    for targets in sets {
        planned_sets::add(tx, user, id, *targets).await?;
    }
    Ok(Some(id))
}

/// Replaces a Planned Exercise with a new one for another Exercise, in the same
/// place and with the same Planned Sets, and returns the new one. History stays
/// with the old one, so one that already has that Exercise is left alone.
/// Returns `None`, changing nothing, unless the user has both and the new
/// Exercise isn't archived.
pub async fn swap(
    tx: &mut WriteTx,
    user: UserId,
    planned: PlannedExerciseId,
    exercise: ExerciseId,
) -> Result<Option<PlannedExerciseId>, Error> {
    let (user, old, exercise) = (user.get(), planned.get(), exercise.get());
    let Some(current) = sqlx::query!(
        "SELECT exercise_id, position FROM planned_exercises WHERE user_id = ? AND id = ?",
        user,
        old,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(None);
    };
    if current.exercise_id == exercise {
        return Ok(Some(planned));
    }
    let Some(new) = sqlx::query_scalar!(
        r#"INSERT INTO planned_exercises (user_id, workout_id, exercise_id, position)
        SELECT old.user_id, old.workout_id, exercises.id, -old.position
        FROM planned_exercises AS old JOIN exercises ON exercises.user_id = old.user_id
        WHERE old.user_id = ? AND old.id = ? AND exercises.id = ?
            AND exercises.archived_at IS NULL
        RETURNING id AS "id!: i64""#,
        user,
        old,
        exercise,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(None);
    };
    sqlx::query!(
        "UPDATE planned_sets SET planned_exercise_id = ?
        WHERE user_id = ? AND planned_exercise_id = ?",
        new,
        user,
        old,
    )
    .execute(tx.conn())
    .await?;
    sqlx::query!(
        "DELETE FROM planned_exercises WHERE user_id = ? AND id = ?",
        user,
        old,
    )
    .execute(tx.conn())
    .await?;
    set_position(tx, user, new, current.position).await?;
    Ok(Some(PlannedExerciseId::new(new)))
}

/// Moves a Planned Exercise one place within its Workout. At the end it's
/// already at, nothing changes. Returns whether the user has it.
pub async fn shift(
    tx: &mut WriteTx,
    user: UserId,
    planned: PlannedExerciseId,
    direction: Direction,
) -> Result<bool, Error> {
    let (user, id) = (user.get(), planned.get());
    let Some(moving) = sqlx::query!(
        "SELECT workout_id, position FROM planned_exercises WHERE user_id = ? AND id = ?",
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
        r#"SELECT id AS "id!", position FROM planned_exercises
        WHERE user_id = ?1 AND workout_id = ?2 AND position * ?3 > ?4 * ?3
        ORDER BY position * ?3 LIMIT 1"#,
        user,
        moving.workout_id,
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

/// Removes a Planned Exercise and its Planned Sets from its Workout. Returns
/// whether the user had it.
pub async fn remove(
    tx: &mut WriteTx,
    user: UserId,
    planned: PlannedExerciseId,
) -> Result<bool, Error> {
    let (user, id) = (user.get(), planned.get());
    let removed = sqlx::query!(
        "DELETE FROM planned_exercises WHERE user_id = ? AND id = ?",
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(removed.rows_affected() == 1)
}

async fn set_position(tx: &mut WriteTx, user: i64, id: i64, position: i64) -> Result<(), Error> {
    sqlx::query!(
        "UPDATE planned_exercises SET position = ? WHERE user_id = ? AND id = ?",
        position,
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}
