use domain::{
    model::{
        ExerciseId, Instant, Kg, LocalDateTime, SessionExerciseId, SessionId, UserId, WorkoutId,
    },
    session::{self as rules, AD_HOC_NAME, Log, Session, SessionExercise, Status, Summary},
};

use crate::{Error, Pool, WriteTx, history, planned_sets, session_exercises::AddedPlanned, sets};

struct SummaryRow {
    id: i64,
    workout_name: Option<String>,
    started_local: Option<i64>,
    ended_local: Option<i64>,
    filled_in: i64,
    sets: i64,
    last_logged: Option<i64>,
}

impl From<SummaryRow> for Summary {
    fn from(row: SummaryRow) -> Self {
        Self {
            session: session_from(row.id, row.workout_name, row.started_local, row.ended_local),
            filled_in: u32::try_from(row.filled_in).unwrap_or(u32::MAX),
            sets: u32::try_from(row.sets).unwrap_or(u32::MAX),
            last_logged: row.last_logged.map(LocalDateTime::from_millis),
        }
    }
}

fn session_from(
    id: i64,
    workout_name: Option<String>,
    started: Option<i64>,
    ended: Option<i64>,
) -> Session {
    let status = match (
        started.map(LocalDateTime::from_millis),
        ended.map(LocalDateTime::from_millis),
    ) {
        (None, _) => Status::NotStarted,
        (Some(started), None) => Status::InProgress { started },
        (Some(started), Some(ended)) => Status::Finished { started, ended },
    };
    Session {
        id: SessionId::new(id),
        name: workout_name.unwrap_or_else(|| AD_HOC_NAME.to_owned()),
        status,
    }
}

/// The result of [`create`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewSession {
    Created(SessionId),
    /// The user already has this unfinished Session, and may have only one.
    /// Nothing was created, and `tx` is still usable.
    AlreadyUnfinished(SessionId),
}

/// Creates an empty, ad hoc Session that hasn't started. The database refuses a
/// second unfinished Session, even from a transaction that raced this one.
pub async fn create(tx: &mut WriteTx, user: UserId, now: Instant) -> Result<NewSession, Error> {
    let (user, now) = (user.get(), now.unix_millis());
    let created = sqlx::query_scalar!(
        r#"INSERT INTO sessions (user_id, created_at) VALUES (?, ?) RETURNING id AS "id!: i64""#,
        user,
        now,
    )
    .fetch_one(tx.conn())
    .await;
    match created {
        Ok(id) => Ok(NewSession::Created(SessionId::new(id))),
        Err(error) if is_unique_violation(&error) => Ok(NewSession::AlreadyUnfinished(
            unfinished_id(tx, user).await?,
        )),
        Err(error) => Err(error),
    }
}

/// The result of [`begin`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Begun {
    Created {
        session: SessionId,
        /// What each Planned Exercise became, in order.
        exercises: Vec<AddedPlanned>,
    },
    /// The user already has this unfinished Session, and may have only one.
    /// Nothing was created, and `tx` is still usable.
    AlreadyUnfinished(SessionId),
    /// The user has no such Workout, or it's archived. Nothing was created.
    NotFound,
}

/// Creates a not-started Session that follows a Workout. Its Planned Exercises
/// are copied in order, each linked to its Session Exercise, with the empty
/// Sets [`planned_boxes`](rules::planned_boxes) gives from its Planned Sets and
/// what was filled in Last Time through it. Later edits to the Workout never
/// change the Session.
pub async fn begin(
    tx: &mut WriteTx,
    user: UserId,
    workout: WorkoutId,
    now: Instant,
) -> Result<Begun, Error> {
    let (user, workout, now) = (user.get(), workout.get(), now.unix_millis());
    let created = sqlx::query_scalar!(
        r#"INSERT INTO sessions (user_id, workout_id, created_at)
        SELECT user_id, id, ? FROM workouts
        WHERE user_id = ? AND id = ? AND archived_at IS NULL
        RETURNING id AS "id!: i64""#,
        now,
        user,
        workout,
    )
    .fetch_optional(tx.conn())
    .await;
    let session = match created {
        Ok(Some(id)) => id,
        Ok(None) => return Ok(Begun::NotFound),
        Err(error) if is_unique_violation(&error) => {
            return Ok(Begun::AlreadyUnfinished(unfinished_id(tx, user).await?));
        }
        Err(error) => return Err(error),
    };
    let planned = sqlx::query!(
        r#"SELECT id AS "id!", exercise_id FROM planned_exercises
        WHERE user_id = ? AND workout_id = ?
        ORDER BY position"#,
        user,
        workout,
    )
    .fetch_all(tx.conn())
    .await?;
    let mut exercises = Vec::with_capacity(planned.len());
    for (position, planned) in (1_i64..).zip(planned) {
        let session_exercise = sqlx::query_scalar!(
            r#"INSERT INTO session_exercises (
                user_id, session_id, planned_exercise_id, exercise_id, position
            ) VALUES (?, ?, ?, ?, ?)
            RETURNING id AS "id!: i64""#,
            user,
            session,
            planned.id,
            planned.exercise_id,
            position,
        )
        .fetch_one(tx.conn())
        .await?;
        let targets: Vec<_> = planned_sets::of(tx.conn(), user, planned.id)
            .await?
            .into_iter()
            .map(|set| set.targets)
            .collect();
        let done = history::filled_in_last_time(tx.conn(), user, planned.id).await?;
        let mut sets = Vec::new();
        for (place, planned_box) in (1_i64..).zip(rules::planned_boxes(&targets, done)) {
            let set = sets::insert_empty(tx, user, session_exercise, place, planned_box);
            sets.push(set.await?);
        }
        exercises.push(AddedPlanned {
            session_exercise: SessionExerciseId::new(session_exercise),
            sets,
        });
    }
    Ok(Begun::Created {
        session: SessionId::new(session),
        exercises,
    })
}

async fn unfinished_id(tx: &mut WriteTx, user: i64) -> Result<SessionId, Error> {
    let id = sqlx::query_scalar!(
        r#"SELECT id AS "id!: i64" FROM sessions
        WHERE user_id = ? AND ended_local IS NULL AND deleted_at IS NULL"#,
        user,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(SessionId::new(id))
}

fn is_unique_violation(error: &Error) -> bool {
    error
        .as_database_error()
        .is_some_and(sqlx::error::DatabaseError::is_unique_violation)
}

/// The user's unfinished Session, if they have one.
pub async fn unfinished(pool: &Pool, user: UserId) -> Result<Option<Summary>, Error> {
    let user = user.get();
    let row = sqlx::query_as!(
        SummaryRow,
        r#"SELECT sessions.id AS "id!", workouts.name AS "workout_name?",
            sessions.started_local, sessions.ended_local,
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
                    AND sets.reps IS NOT NULL
            ) AS "filled_in!: i64",
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "sets!: i64",
            (
                SELECT max(sets.logged_local) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "last_logged?: i64"
        FROM sessions
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.ended_local IS NULL
            AND sessions.deleted_at IS NULL"#,
        user,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(Summary::from))
}

/// The user's most recently finished Session, if they have one.
pub async fn last_finished(pool: &Pool, user: UserId) -> Result<Option<Summary>, Error> {
    let user = user.get();
    let row = sqlx::query_as!(
        SummaryRow,
        r#"SELECT sessions.id AS "id!", workouts.name AS "workout_name?",
            sessions.started_local, sessions.ended_local,
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
                    AND sets.reps IS NOT NULL
            ) AS "filled_in!: i64",
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "sets!: i64",
            (
                SELECT max(sets.logged_local) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "last_logged?: i64"
        FROM sessions
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.ended_local IS NOT NULL
            AND sessions.deleted_at IS NULL
        ORDER BY sessions.ended_local DESC, sessions.id DESC
        LIMIT 1"#,
        user,
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(Summary::from))
}

/// One of the user's Sessions with its Session Exercises and their Sets.
pub async fn log(pool: &Pool, user: UserId, session: SessionId) -> Result<Option<Log>, Error> {
    let (user, id) = (user.get(), session.get());
    let mut snapshot = pool.begin().await?;
    let Some(row) = sqlx::query!(
        r#"SELECT sessions.id AS "id!", workouts.name AS "workout_name?",
            sessions.started_local, sessions.ended_local
        FROM sessions
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.id = ? AND sessions.deleted_at IS NULL"#,
        user,
        id,
    )
    .fetch_optional(&mut *snapshot)
    .await?
    else {
        return Ok(None);
    };
    let rows = sqlx::query!(
        r#"SELECT se.id AS "id!", exercises.id AS "exercise_id!", exercises.name,
            exercises.load_step_g
        FROM session_exercises AS se
        JOIN exercises ON exercises.id = se.exercise_id AND exercises.user_id = se.user_id
        WHERE se.user_id = ? AND se.session_id = ?
        ORDER BY se.position"#,
        user,
        id,
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let mut sets = sets::of_session(&mut snapshot, user, id).await?;
    let exercises = rows
        .into_iter()
        .map(|row| {
            let exercise = SessionExerciseId::new(row.id);
            SessionExercise {
                id: exercise,
                exercise: ExerciseId::new(row.exercise_id),
                name: row.name,
                load_step: row.load_step_g.and_then(Kg::from_grams),
                sets: sets.remove(&exercise).unwrap_or_default(),
            }
        })
        .collect();
    Ok(Some(Log {
        session: session_from(row.id, row.workout_name, row.started_local, row.ended_local),
        exercises,
    }))
}

/// Starts an unfinished Session at `at`. One already started keeps its start.
/// Returns whether the user has it unfinished.
pub async fn start(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
    at: LocalDateTime,
) -> Result<bool, Error> {
    let (user, session, at) = (user.get(), session.get(), at.millis());
    let started = sqlx::query!(
        "UPDATE sessions SET started_local = coalesce(started_local, ?)
        WHERE user_id = ? AND id = ? AND ended_local IS NULL AND deleted_at IS NULL",
        at,
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    Ok(started.rows_affected() == 1)
}

/// What [`finish`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finished {
    /// It has an end, and its empty Sets and the Session Exercises left
    /// without any are gone.
    Finished,
    /// No Set is filled in, so there's nothing to finish. Nothing changed.
    NothingFilledIn,
    /// The user has no such unfinished Session.
    NotFound,
}

/// Finishes a Session at `at`, or at its start if that's later. Empty Sets are
/// dropped, then any Session Exercise left without Sets. Without Start, it
/// starts when its first Set was filled in.
pub async fn finish(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
    at: LocalDateTime,
) -> Result<Finished, Error> {
    let (user, session, at) = (user.get(), session.get(), at.millis());
    let Some(found) = sqlx::query!(
        r#"SELECT sessions.started_local, (
            SELECT min(sets.logged_local) FROM sets JOIN session_exercises AS se
                ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
            WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
        ) AS "first_logged?: i64"
        FROM sessions
        WHERE user_id = ? AND id = ? AND ended_local IS NULL AND deleted_at IS NULL"#,
        user,
        session,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(Finished::NotFound);
    };
    let Some(first_logged) = found.first_logged else {
        return Ok(Finished::NothingFilledIn);
    };
    sqlx::query!(
        "DELETE FROM sets WHERE user_id = ?1 AND reps IS NULL AND session_exercise_id IN (
            SELECT id FROM session_exercises WHERE user_id = ?1 AND session_id = ?2
        )",
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    sqlx::query!(
        "DELETE FROM session_exercises
        WHERE user_id = ?1 AND session_id = ?2 AND NOT EXISTS (
            SELECT 1 FROM sets
            WHERE sets.session_exercise_id = session_exercises.id AND sets.user_id = ?1
        )",
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    let started = found.started_local.unwrap_or(first_logged);
    let ended = at.max(started);
    sqlx::query!(
        "UPDATE sessions SET started_local = ?, ended_local = ? WHERE user_id = ? AND id = ?",
        started,
        ended,
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    Ok(Finished::Finished)
}

/// Hides a Session and everything in it as of `now`. Returns whether the user
/// had it.
pub async fn delete(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
    now: Instant,
) -> Result<bool, Error> {
    let (user, session, now) = (user.get(), session.get(), now.unix_millis());
    let deleted = sqlx::query!(
        "UPDATE sessions SET deleted_at = ? WHERE user_id = ? AND id = ? AND deleted_at IS NULL",
        now,
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    Ok(deleted.rows_affected() == 1)
}

/// The user's Sessions: the unfinished one first, then the finished ones, the
/// latest start first.
pub async fn list(pool: &Pool, user: UserId) -> Result<Vec<Summary>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        SummaryRow,
        r#"SELECT sessions.id AS "id!", workouts.name AS "workout_name?",
            sessions.started_local, sessions.ended_local,
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
                    AND sets.reps IS NOT NULL
            ) AS "filled_in!: i64",
            (
                SELECT count(*) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "sets!: i64",
            (
                SELECT max(sets.logged_local) FROM sets JOIN session_exercises AS se
                    ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
                WHERE se.session_id = sessions.id AND se.user_id = sessions.user_id
            ) AS "last_logged?: i64"
        FROM sessions
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.deleted_at IS NULL
        ORDER BY sessions.ended_local IS NULL DESC, sessions.started_local DESC,
            sessions.id DESC"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Summary::from).collect())
}

/// What [`set_times`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimesChanged {
    Saved,
    /// The end is before the start. Nothing changed.
    EndBeforeStart,
    /// The user has no such finished Session.
    NotFound,
}

/// Changes when a finished Session started and ended.
pub async fn set_times(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
    started: LocalDateTime,
    ended: LocalDateTime,
) -> Result<TimesChanged, Error> {
    if ended < started {
        let found = sqlx::query_scalar!(
            r#"SELECT id AS "id!: i64" FROM sessions
            WHERE user_id = ? AND id = ? AND ended_local IS NOT NULL AND deleted_at IS NULL"#,
            user.get(),
            session.get(),
        )
        .fetch_optional(tx.conn())
        .await?;
        return Ok(match found {
            Some(_) => TimesChanged::EndBeforeStart,
            None => TimesChanged::NotFound,
        });
    }
    let (user, session) = (user.get(), session.get());
    let (started, ended) = (started.millis(), ended.millis());
    let changed = sqlx::query!(
        "UPDATE sessions SET started_local = ?, ended_local = ?
        WHERE user_id = ? AND id = ? AND ended_local IS NOT NULL AND deleted_at IS NULL",
        started,
        ended,
        user,
        session,
    )
    .execute(tx.conn())
    .await?;
    Ok(if changed.rows_affected() == 1 {
        TimesChanged::Saved
    } else {
        TimesChanged::NotFound
    })
}

/// Removes for good, with everything in them, the Sessions of every user that
/// were deleted before `deleted_before`. Returns how many. Only the purge task
/// calls it, which is why it takes no `UserId`.
pub async fn purge(tx: &mut WriteTx, deleted_before: Instant) -> Result<u64, Error> {
    let before = deleted_before.unix_millis();
    let purged = sqlx::query!(
        "DELETE FROM sessions WHERE deleted_at IS NOT NULL AND deleted_at < ?",
        before,
    )
    .execute(tx.conn())
    .await?;
    Ok(purged.rows_affected())
}

/// Who a deleted Session belongs to. Only the admin's `chalkbook session
/// restore` calls it, knowing just the Session's id, which is why it takes no
/// `UserId`.
pub async fn deleted_owner(pool: &Pool, session: SessionId) -> Result<Option<UserId>, Error> {
    let session = session.get();
    let owner = sqlx::query_scalar!(
        r#"SELECT user_id AS "user_id!: i64" FROM sessions
        WHERE id = ? AND deleted_at IS NOT NULL"#,
        session,
    )
    .fetch_optional(pool)
    .await?;
    Ok(owner.map(UserId::new))
}

/// What [`restore`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    Restored,
    /// It's unfinished, and the user has this other unfinished Session, and
    /// may have only one. Nothing changed, and `tx` is still usable.
    AlreadyUnfinished(SessionId),
    /// The user has no such deleted Session.
    NotDeleted,
}

/// Undoes [`delete`], unless that would give the user a second unfinished
/// Session.
pub async fn restore(
    tx: &mut WriteTx,
    user: UserId,
    session: SessionId,
) -> Result<Restored, Error> {
    let (user, session) = (user.get(), session.get());
    let restored = sqlx::query!(
        "UPDATE sessions SET deleted_at = NULL
        WHERE user_id = ? AND id = ? AND deleted_at IS NOT NULL",
        user,
        session,
    )
    .execute(tx.conn())
    .await;
    match restored {
        Ok(done) if done.rows_affected() == 1 => Ok(Restored::Restored),
        Ok(_) => Ok(Restored::NotDeleted),
        Err(error) if is_unique_violation(&error) => {
            Ok(Restored::AlreadyUnfinished(unfinished_id(tx, user).await?))
        }
        Err(error) => Err(error),
    }
}
