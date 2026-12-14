use domain::{
    model::{ExerciseId, Instant, PlannedExerciseId, UserId, WorkoutId},
    workout::{NextUp, NextWorkout, Plan, PlannedExercise, Workout, WorkoutName},
};

use crate::{Error, Pool, WriteTx, planned_sets};

struct Row {
    id: i64,
    name: String,
    next_id: Option<i64>,
    next_name: Option<String>,
    archived: bool,
}

impl From<Row> for Workout {
    fn from(row: Row) -> Self {
        Self {
            id: WorkoutId::new(row.id),
            name: row.name,
            next: row
                .next_id
                .zip(row.next_name)
                .map(|(id, name)| NextWorkout {
                    id: WorkoutId::new(id),
                    name,
                }),
            archived: row.archived,
        }
    }
}

/// The user's Workouts that aren't archived, by name.
pub async fn active(pool: &Pool, user: UserId) -> Result<Vec<Workout>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT workouts.id AS "id!", workouts.name,
            following.id AS "next_id?", following.name AS "next_name?",
            workouts.archived_at IS NOT NULL AS "archived!: bool"
        FROM workouts
        LEFT JOIN workouts AS following
            ON following.id = workouts.next_workout_id AND following.user_id = workouts.user_id
        WHERE workouts.user_id = ? AND workouts.archived_at IS NULL
        ORDER BY workouts.name COLLATE NOCASE"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Workout::from).collect())
}

/// The user's archived Workouts, by name.
pub async fn archived(pool: &Pool, user: UserId) -> Result<Vec<Workout>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT workouts.id AS "id!", workouts.name,
            following.id AS "next_id?", following.name AS "next_name?",
            workouts.archived_at IS NOT NULL AS "archived!: bool"
        FROM workouts
        LEFT JOIN workouts AS following
            ON following.id = workouts.next_workout_id AND following.user_id = workouts.user_id
        WHERE workouts.user_id = ? AND workouts.archived_at IS NOT NULL
        ORDER BY workouts.name COLLATE NOCASE"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Workout::from).collect())
}

/// Whether any of the user's Sessions followed the Workout, counting deleted
/// ones until they're purged. Such a Workout is archived, never deleted.
pub async fn followed(pool: &Pool, user: UserId, workout: WorkoutId) -> Result<bool, Error> {
    let (user, workout) = (user.get(), workout.get());
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
            SELECT 1 FROM sessions WHERE user_id = ? AND workout_id = ?
        ) AS "followed!: bool""#,
        user,
        workout,
    )
    .fetch_one(pool)
    .await
}

/// What Today suggests beginning, from the most recently finished Session that
/// isn't deleted. An archived next is never suggested.
pub async fn next_up(pool: &Pool, user: UserId) -> Result<NextUp, Error> {
    let user = user.get();
    let Some(last) = sqlx::query!(
        r#"SELECT behind.name AS "after?", following.id AS "next_id?"
        FROM sessions
        LEFT JOIN workouts AS behind
            ON behind.id = sessions.workout_id AND behind.user_id = sessions.user_id
        LEFT JOIN workouts AS following
            ON following.id = behind.next_workout_id AND following.user_id = behind.user_id
            AND following.archived_at IS NULL
        WHERE sessions.user_id = ? AND sessions.ended_local IS NOT NULL
            AND sessions.deleted_at IS NULL
        ORDER BY sessions.ended_local DESC, sessions.id DESC
        LIMIT 1"#,
        user,
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(NextUp::Nothing);
    };
    Ok(match (last.after, last.next_id) {
        (None, _) => NextUp::AfterAdHoc,
        (Some(after), Some(id)) => NextUp::Workout {
            id: WorkoutId::new(id),
            after,
        },
        (Some(_), None) => NextUp::Nothing,
    })
}

/// One of the user's Workouts with its Planned Exercises and their Planned Sets.
pub async fn plan(pool: &Pool, user: UserId, workout: WorkoutId) -> Result<Option<Plan>, Error> {
    let user = user.get();
    let workout = workout.get();
    let mut snapshot = pool.begin().await?;
    let Some(row) = sqlx::query_as!(
        Row,
        r#"SELECT workouts.id AS "id!", workouts.name,
            following.id AS "next_id?", following.name AS "next_name?",
            workouts.archived_at IS NOT NULL AS "archived!: bool"
        FROM workouts
        LEFT JOIN workouts AS following
            ON following.id = workouts.next_workout_id AND following.user_id = workouts.user_id
        WHERE workouts.user_id = ? AND workouts.id = ?"#,
        user,
        workout,
    )
    .fetch_optional(&mut *snapshot)
    .await?
    else {
        return Ok(None);
    };
    let planned = sqlx::query!(
        r#"SELECT planned_exercises.id AS "id!", exercises.id AS "exercise_id!", exercises.name
        FROM planned_exercises
        JOIN exercises
            ON exercises.id = planned_exercises.exercise_id
            AND exercises.user_id = planned_exercises.user_id
        WHERE planned_exercises.user_id = ? AND planned_exercises.workout_id = ?
        ORDER BY planned_exercises.position"#,
        user,
        workout,
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let mut exercises = Vec::with_capacity(planned.len());
    for row in planned {
        exercises.push(PlannedExercise {
            id: PlannedExerciseId::new(row.id),
            exercise: ExerciseId::new(row.exercise_id),
            name: row.name,
            sets: planned_sets::of(&mut snapshot, user, row.id).await?,
        });
    }
    Ok(Some(Plan {
        workout: row.into(),
        exercises,
    }))
}

/// The result of [`create`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewWorkout {
    Created(WorkoutId),
    /// The user already has a Workout with that name in some case: this one.
    NameTaken(String),
}

/// Adds an empty Workout. A taken name leaves `tx` usable.
pub async fn create(
    tx: &mut WriteTx,
    user: UserId,
    name: &WorkoutName,
) -> Result<NewWorkout, Error> {
    if let Some((_, holder)) = find_by_name(tx, user, name).await? {
        return Ok(NewWorkout::NameTaken(holder));
    }
    let user = user.get();
    let name = name.as_str();
    let id = sqlx::query_scalar!(
        r#"INSERT INTO workouts (user_id, name) VALUES (?, ?) RETURNING id AS "id!: i64""#,
        user,
        name,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(NewWorkout::Created(WorkoutId::new(id)))
}

/// The result of [`rename`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renamed {
    Saved,
    /// Another of the user's Workouts has that name in some case: this one.
    /// Nothing changed.
    NameTaken(String),
    /// The user has no such Workout.
    NotFound,
}

/// Changes a Workout's name.
pub async fn rename(
    tx: &mut WriteTx,
    user: UserId,
    workout: WorkoutId,
    name: &WorkoutName,
) -> Result<Renamed, Error> {
    if let Some((id, holder)) = find_by_name(tx, user, name).await?
        && id != workout
    {
        return Ok(Renamed::NameTaken(holder));
    }
    let user = user.get();
    let workout = workout.get();
    let name = name.as_str();
    let renamed = sqlx::query!(
        "UPDATE workouts SET name = ? WHERE user_id = ? AND id = ?",
        name,
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    Ok(if renamed.rows_affected() == 1 {
        Renamed::Saved
    } else {
        Renamed::NotFound
    })
}

/// Points a Workout at the one that usually follows it, which may be itself, or
/// at none. Returns `false`, changing nothing, unless the user has both and
/// `next` isn't archived.
pub async fn set_next(
    tx: &mut WriteTx,
    user: UserId,
    workout: WorkoutId,
    next: Option<WorkoutId>,
) -> Result<bool, Error> {
    let user = user.get();
    let workout = workout.get();
    let next = next.map(WorkoutId::get);
    let updated = sqlx::query!(
        "UPDATE workouts SET next_workout_id = ?1
        WHERE user_id = ?2 AND id = ?3 AND (
            ?1 IS NULL OR EXISTS (
                SELECT 1 FROM workouts AS following
                WHERE following.id = ?1 AND following.user_id = ?2
                    AND following.archived_at IS NULL
            )
        )",
        next,
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    Ok(updated.rows_affected() == 1)
}

/// What [`delete`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deleted {
    Deleted,
    /// A Session followed it, so it can only be [archived](archive). Nothing
    /// changed.
    Followed,
    /// The user has no such Workout.
    NotFound,
}

/// Deletes a Workout and its plan, clearing other Workouts' pointers to it,
/// unless a Session followed it.
pub async fn delete(tx: &mut WriteTx, user: UserId, workout: WorkoutId) -> Result<Deleted, Error> {
    let (user, workout) = (user.get(), workout.get());
    let Some(found) = sqlx::query!(
        r#"SELECT EXISTS (
            SELECT 1 FROM sessions WHERE user_id = ?1 AND workout_id = ?2
        ) AS "followed!: bool"
        FROM workouts WHERE user_id = ?1 AND id = ?2"#,
        user,
        workout,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(Deleted::NotFound);
    };
    if found.followed {
        return Ok(Deleted::Followed);
    }
    clear_pointers_to(tx, user, workout).await?;
    sqlx::query!(
        "DELETE FROM workouts WHERE user_id = ? AND id = ?",
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    Ok(Deleted::Deleted)
}

/// Archives a Workout as of `now`, clearing other Workouts' pointers to it. It
/// keeps its plan and its own next. Returns whether the user has it.
pub async fn archive(
    tx: &mut WriteTx,
    user: UserId,
    workout: WorkoutId,
    now: Instant,
) -> Result<bool, Error> {
    let (user, workout, now) = (user.get(), workout.get(), now.unix_millis());
    let archived = sqlx::query!(
        "UPDATE workouts SET archived_at = coalesce(archived_at, ?) WHERE user_id = ? AND id = ?",
        now,
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    if archived.rows_affected() == 0 {
        return Ok(false);
    }
    clear_pointers_to(tx, user, workout).await?;
    Ok(true)
}

/// Undoes [`archive`]. The pointers it cleared stay cleared. Returns whether
/// the user has the Workout.
pub async fn unarchive(tx: &mut WriteTx, user: UserId, workout: WorkoutId) -> Result<bool, Error> {
    let (user, workout) = (user.get(), workout.get());
    let unarchived = sqlx::query!(
        "UPDATE workouts SET archived_at = NULL WHERE user_id = ? AND id = ?",
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    Ok(unarchived.rows_affected() == 1)
}

async fn clear_pointers_to(tx: &mut WriteTx, user: i64, workout: i64) -> Result<(), Error> {
    sqlx::query!(
        "UPDATE workouts SET next_workout_id = NULL
        WHERE user_id = ?1 AND next_workout_id = ?2 AND id <> ?2",
        user,
        workout,
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}

async fn find_by_name(
    tx: &mut WriteTx,
    user: UserId,
    name: &WorkoutName,
) -> Result<Option<(WorkoutId, String)>, Error> {
    let user = user.get();
    let name = name.as_str();
    let row = sqlx::query!(
        r#"SELECT id AS "id!", name FROM workouts
        WHERE user_id = ? AND name = ? COLLATE NOCASE"#,
        user,
        name,
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(row.map(|row| (WorkoutId::new(row.id), row.name)))
}
