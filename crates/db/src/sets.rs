use std::collections::HashMap;

use domain::{
    model::{Kg, LocalDateTime, Rpe, SessionExerciseId, SessionId, SetId, SetType, UserId},
    session::{self, Done, PlannedBox, Set},
};
use sqlx::SqliteConnection;

use crate::{
    Error, WriteTx,
    planned_sets::{Columns, TargetColumns},
};

pub(crate) struct Row {
    pub(crate) id: i64,
    pub(crate) session_exercise_id: i64,
    pub(crate) set_type: String,
    pub(crate) load_g: Option<i64>,
    pub(crate) reps: Option<i64>,
    pub(crate) rpe_x10: Option<i64>,
    pub(crate) partial_reps: Option<i64>,
    pub(crate) mini_set_reps: Option<String>,
    pub(crate) is_extra: bool,
    pub(crate) logged_local: Option<i64>,
    pub(crate) target_reps_min: Option<i64>,
    pub(crate) target_reps_max: Option<i64>,
    pub(crate) target_rpe_x10: Option<i64>,
    pub(crate) target_backoff_pct: Option<i64>,
    pub(crate) target_mini_reps: Option<i64>,
    pub(crate) target_mini_count: Option<i64>,
}

impl Row {
    pub(crate) fn set(self) -> Result<(SessionExerciseId, Set), Error> {
        let id = self.id;
        let invalid = || Error::Decode(format!("set {id} has invalid values").into());
        let count = |value: Option<i64>| {
            value
                .map(|value| u16::try_from(value).map_err(|_| invalid()))
                .transpose()
        };
        let targets = TargetColumns {
            set_type: self.set_type,
            reps_min: self.target_reps_min,
            reps_max: self.target_reps_max,
            rpe_x10: self.target_rpe_x10,
            backoff_pct: self.target_backoff_pct,
            mini_reps: self.target_mini_reps,
            mini_count: self.target_mini_count,
        }
        .targets()
        .ok_or_else(invalid)?;
        let mini_sets = match self.mini_set_reps.as_deref() {
            None => Vec::new(),
            Some(json) => mini_sets_from_json(json).ok_or_else(invalid)?,
        };
        let done = Done {
            load: self.load_g.and_then(Kg::from_grams),
            reps: count(self.reps)?,
            rpe: self
                .rpe_x10
                .and_then(|tenths| u8::try_from(tenths).ok())
                .and_then(Rpe::from_tenths),
            partial_reps: count(self.partial_reps)?,
            mini_sets,
        };
        let set = Set {
            id: SetId::new(id),
            targets,
            is_extra: self.is_extra,
            done,
            logged: self.logged_local.map(LocalDateTime::from_millis),
        };
        Ok((SessionExerciseId::new(self.session_exercise_id), set))
    }
}

fn mini_sets_from_json(json: &str) -> Option<Vec<u16>> {
    let inside = json.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inside.is_empty() {
        return Some(Vec::new());
    }
    inside
        .split(',')
        .map(|reps| reps.trim().parse().ok())
        .collect()
}

fn mini_sets_json(mini_sets: &[u16]) -> Option<String> {
    let listed: Vec<String> = mini_sets.iter().map(u16::to_string).collect();
    (!listed.is_empty()).then(|| format!("[{}]", listed.join(",")))
}

pub(crate) async fn of_session(
    conn: &mut SqliteConnection,
    user: i64,
    session: i64,
) -> Result<HashMap<SessionExerciseId, Vec<Set>>, Error> {
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT sets.id AS "id!", sets.session_exercise_id, sets.set_type, sets.load_g,
            sets.reps, sets.rpe_x10, sets.partial_reps, sets.mini_set_reps,
            sets.is_extra AS "is_extra: bool", sets.logged_local, sets.target_reps_min,
            sets.target_reps_max, sets.target_rpe_x10, sets.target_backoff_pct,
            sets.target_mini_reps, sets.target_mini_count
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
        let (session_exercise, set) = row.set()?;
        sets.entry(session_exercise).or_default().push(set);
    }
    Ok(sets)
}

pub(crate) async fn insert_empty(
    tx: &mut WriteTx,
    user: i64,
    session_exercise: i64,
    position: i64,
    planned: PlannedBox,
) -> Result<SetId, Error> {
    let targets = Columns::from(planned.targets);
    let id = sqlx::query_scalar!(
        r#"INSERT INTO sets (
            user_id, session_exercise_id, position, set_type, is_extra, target_reps_min,
            target_reps_max, target_rpe_x10, target_backoff_pct, target_mini_reps,
            target_mini_count
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        RETURNING id AS "id!: i64""#,
        user,
        session_exercise,
        position,
        targets.set_type,
        planned.is_extra,
        targets.reps_min,
        targets.reps_max,
        targets.rpe_x10,
        targets.backoff_pct,
        targets.mini_reps,
        targets.mini_count,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(SetId::new(id))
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

/// Records what was done in a Set, keeping only what its Set Type has. It's
/// stamped as logged at `now`, or at its Session's end once that's finished,
/// when it first has reps, and loses that stamp if its reps are cleared.
/// Returns the Set's Session, or `None` unless the user has the Set.
pub async fn save(
    tx: &mut WriteTx,
    user: UserId,
    set: SetId,
    done: Done,
    now: LocalDateTime,
) -> Result<Option<SessionId>, Error> {
    let (user, set) = (user.get(), set.get());
    let Some(found) = sqlx::query!(
        r#"SELECT sessions.id AS "session!: i64", sessions.ended_local, sets.set_type FROM sets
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
    let set_type = SetType::from_key(&found.set_type).ok_or_else(|| {
        Error::Decode(format!("set {set} has the Set Type {}", found.set_type).into())
    })?;
    let done = session::done_as(done, set_type);
    let load = done.load.map(Kg::grams);
    let reps = done.reps;
    let rpe = done.rpe.map(Rpe::tenths);
    let partial_reps = done.partial_reps;
    let mini_sets = mini_sets_json(&done.mini_sets);
    let now = found.ended_local.unwrap_or(now.millis());
    sqlx::query!(
        "UPDATE sets SET load_g = ?1, reps = ?2, rpe_x10 = ?3, partial_reps = ?4,
            mini_set_reps = ?5,
            logged_local = CASE WHEN ?2 IS NULL THEN NULL ELSE coalesce(logged_local, ?6) END
        WHERE user_id = ?7 AND id = ?8",
        load,
        reps,
        rpe,
        partial_reps,
        mini_sets,
        now,
        user,
        set,
    )
    .execute(tx.conn())
    .await?;
    Ok(Some(SessionId::new(found.session)))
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

/// Changes a Set's Set Type, keeping its Load, reps, RPE and the targets both
/// types have, and dropping the rest. Returns the Set's Session, or `None`
/// unless the user has the Set.
pub async fn change_type(
    tx: &mut WriteTx,
    user: UserId,
    set: SetId,
    set_type: SetType,
) -> Result<Option<SessionId>, Error> {
    let (user, id) = (user.get(), set.get());
    let Some(row) = sqlx::query_as!(
        Row,
        r#"SELECT sets.id AS "id!", sets.session_exercise_id, sets.set_type, sets.load_g,
            sets.reps, sets.rpe_x10, sets.partial_reps, sets.mini_set_reps,
            sets.is_extra AS "is_extra: bool", sets.logged_local, sets.target_reps_min,
            sets.target_reps_max, sets.target_rpe_x10, sets.target_backoff_pct,
            sets.target_mini_reps, sets.target_mini_count
        FROM sets
        JOIN session_exercises AS se
            ON se.id = sets.session_exercise_id AND se.user_id = sets.user_id
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        WHERE sets.user_id = ? AND sets.id = ? AND sessions.deleted_at IS NULL"#,
        user,
        id,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(None);
    };
    let (_, found) = row.set()?;
    let changed = session::with_type(found, set_type);
    let targets = Columns::from(changed.targets);
    let done = changed.done;
    let rpe = done.rpe.map(Rpe::tenths);
    let mini_sets = mini_sets_json(&done.mini_sets);
    let session = sqlx::query_scalar!(
        r#"UPDATE sets SET set_type = ?1, rpe_x10 = ?2, partial_reps = ?3, mini_set_reps = ?4,
            target_reps_min = ?5, target_reps_max = ?6, target_rpe_x10 = ?7,
            target_backoff_pct = ?8, target_mini_reps = ?9, target_mini_count = ?10
        WHERE user_id = ?11 AND id = ?12
        RETURNING (
            SELECT session_id FROM session_exercises
            WHERE id = sets.session_exercise_id AND user_id = sets.user_id
        ) AS "session!: i64""#,
        targets.set_type,
        rpe,
        done.partial_reps,
        mini_sets,
        targets.reps_min,
        targets.reps_max,
        targets.rpe_x10,
        targets.backoff_pct,
        targets.mini_reps,
        targets.mini_count,
        user,
        id,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(Some(SessionId::new(session)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_sets_are_stored_as_a_json_array_and_read_back() {
        for mini_sets in [vec![4, 4, 3], vec![12], vec![]] {
            let json = mini_sets_json(&mini_sets);
            let read = json
                .as_deref()
                .map_or(Some(Vec::new()), mini_sets_from_json);
            assert_eq!(read, Some(mini_sets));
        }
        assert_eq!(mini_sets_json(&[4, 3]).as_deref(), Some("[4,3]"));
        assert_eq!(mini_sets_from_json("[ 4, 3 ]"), Some(vec![4, 3]));
        assert_eq!(mini_sets_from_json("[]"), Some(Vec::new()));
        for invalid in ["4,3", "[4,x]", "[-1]", "[4,]"] {
            assert_eq!(mini_sets_from_json(invalid), None, "{invalid}");
        }
    }
}
