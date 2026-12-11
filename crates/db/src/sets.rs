use std::collections::HashMap;

use domain::{
    model::{Kg, LocalDateTime, Rpe, SessionExerciseId, SessionId, SetId, UserId},
    session::{Done, Set},
};
use sqlx::SqliteConnection;

use crate::{Error, WriteTx, planned_sets::TargetColumns};

pub(crate) async fn of_session(
    conn: &mut SqliteConnection,
    user: i64,
    session: i64,
) -> Result<HashMap<SessionExerciseId, Vec<Set>>, Error> {
    let rows = sqlx::query!(
        r#"SELECT sets.id AS "id!", sets.session_exercise_id, sets.set_type, sets.load_g,
            sets.reps, sets.rpe_x10, sets.is_extra AS "is_extra: bool", sets.logged_local,
            sets.target_reps_min, sets.target_reps_max, sets.target_rpe_x10,
            sets.target_backoff_pct, sets.target_mini_reps, sets.target_mini_count
        FROM sets
        JOIN session_exercises AS se
            ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
        WHERE sets.user_id = ? AND se.session_id = ?
        ORDER BY se.position, sets.position"#,
        user,
        session,
    )
    .fetch_all(conn)
    .await?;
    let mut sets: HashMap<SessionExerciseId, Vec<Set>> = HashMap::new();
    for row in rows {
        let invalid = || Error::Decode(format!("set {} has invalid values", row.id).into());
        let targets = TargetColumns {
            set_type: row.set_type,
            reps_min: row.target_reps_min,
            reps_max: row.target_reps_max,
            rpe_x10: row.target_rpe_x10,
            backoff_pct: row.target_backoff_pct,
            mini_reps: row.target_mini_reps,
            mini_count: row.target_mini_count,
        }
        .targets()
        .ok_or_else(invalid)?;
        let reps = row
            .reps
            .map(|reps| u16::try_from(reps).map_err(|_| invalid()))
            .transpose()?;
        let done = Done {
            load: row.load_g.and_then(Kg::from_grams),
            reps,
            rpe: row
                .rpe_x10
                .and_then(|tenths| u8::try_from(tenths).ok())
                .and_then(Rpe::from_tenths),
        };
        sets.entry(SessionExerciseId::new(row.session_exercise_id))
            .or_default()
            .push(Set {
                id: SetId::new(row.id),
                targets,
                is_extra: row.is_extra,
                done,
                logged: row.logged_local.map(LocalDateTime::from_millis),
            });
    }
    Ok(sets)
}

/// Adds an empty Set to the end of a Session Exercise, with the Set Type and
/// targets of the one before it, or as a Straight Set with no targets if it
/// has none. Returns `None` unless the user has that Session Exercise.
pub async fn add(
    tx: &mut WriteTx,
    user: UserId,
    session_exercise: SessionExerciseId,
) -> Result<Option<SetId>, Error> {
    let (user, session_exercise) = (user.get(), session_exercise.get());
    let id = sqlx::query_scalar!(
        r#"INSERT INTO sets (
            user_id, session_exercise_id, position, set_type, is_extra, target_reps_min,
            target_reps_max, target_rpe_x10, target_backoff_pct, target_mini_reps,
            target_mini_count
        )
        SELECT se.user_id, se.id, coalesce(previous.position, 0) + 1,
            coalesce(previous.set_type, 'straight'), 0, previous.target_reps_min,
            previous.target_reps_max, previous.target_rpe_x10, previous.target_backoff_pct,
            previous.target_mini_reps, previous.target_mini_count
        FROM session_exercises AS se
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        LEFT JOIN sets AS previous ON previous.id = (
            SELECT id FROM sets
            WHERE session_exercise_id = se.id AND user_id = se.user_id
            ORDER BY position DESC LIMIT 1
        )
        WHERE se.user_id = ? AND se.id = ? AND sessions.deleted_at IS NULL
        RETURNING id AS "id!: i64""#,
        user,
        session_exercise,
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(id.map(SetId::new))
}

/// Records what was done in a Set. It's stamped as logged at `now`, or at its
/// Session's end once that's finished, when it first has reps, and loses that
/// stamp if its reps are cleared. A To Failure Set never keeps an RPE. Returns
/// the Set's Session, or `None` unless the user has the Set.
pub async fn save(
    tx: &mut WriteTx,
    user: UserId,
    set: SetId,
    done: Done,
    now: LocalDateTime,
) -> Result<Option<SessionId>, Error> {
    let (user, set) = (user.get(), set.get());
    let Some(session) = sqlx::query!(
        r#"SELECT sessions.id AS "id!: i64", sessions.ended_local FROM sets
        JOIN session_exercises AS se
            ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        WHERE sets.user_id = ? AND sets.id = ? AND sessions.deleted_at IS NULL"#,
        user,
        set,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(None);
    };
    let load = done.load.map(Kg::grams);
    let reps = done.reps;
    let rpe = done.rpe.map(Rpe::tenths);
    let now = session.ended_local.unwrap_or(now.millis());
    sqlx::query!(
        "UPDATE sets SET load_g = ?1, reps = ?2,
            rpe_x10 = CASE WHEN set_type = 'to_failure' THEN NULL ELSE ?3 END,
            logged_local = CASE WHEN ?2 IS NULL THEN NULL ELSE coalesce(logged_local, ?4) END
        WHERE user_id = ?5 AND id = ?6",
        load,
        reps,
        rpe,
        now,
        user,
        set,
    )
    .execute(tx.conn())
    .await?;
    Ok(Some(SessionId::new(session.id)))
}

/// Changes when a filled-in Set was logged, to backdate it. Returns whether
/// the user has the Set and it's filled in.
pub async fn set_logged(
    tx: &mut WriteTx,
    user: UserId,
    set: SetId,
    at: LocalDateTime,
) -> Result<bool, Error> {
    let (user, set, at) = (user.get(), set.get(), at.millis());
    let changed = sqlx::query!(
        "UPDATE sets SET logged_local = ?1
        WHERE user_id = ?2 AND id = ?3 AND logged_local IS NOT NULL AND EXISTS (
            SELECT 1 FROM session_exercises AS se
            JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
            WHERE se.id = sets.session_exercise_id AND se.user_id = ?2
                AND sessions.deleted_at IS NULL
        )",
        at,
        user,
        set,
    )
    .execute(tx.conn())
    .await?;
    Ok(changed.rows_affected() == 1)
}
