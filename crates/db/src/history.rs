use std::collections::{BTreeMap, HashMap};

use domain::{
    history::LastTime,
    model::{ExerciseId, LocalDateTime, SessionExerciseId, SessionId, UserId},
    progress::PastSession,
    session::{AD_HOC_NAME, Set},
};

use crate::{Error, Pool, sets::Row};

struct Matched {
    id: i64,
    started_local: i64,
    workout_name: Option<String>,
}

/// The Last Time of one of the user's Session Exercises. It's the Session
/// Exercise with a filled-in Set from the most recently finished other Session
/// that followed the same Planned Exercise, or failing that, that did the same
/// Exercise. Deleted Sessions don't count. `None` if there's none, or the user
/// has no such Session Exercise.
pub async fn last_time(
    pool: &Pool,
    user: UserId,
    session_exercise: SessionExerciseId,
) -> Result<Option<LastTime>, Error> {
    let (user, id) = (user.get(), session_exercise.get());
    let mut snapshot = pool.begin().await?;
    let planned = sqlx::query_as!(
        Matched,
        r#"SELECT se.id AS "id!", sessions.started_local AS "started_local!",
            workouts.name AS "workout_name?"
        FROM session_exercises AS cur
        JOIN session_exercises AS se
            ON se.planned_exercise_id = cur.planned_exercise_id AND se.user_id = cur.user_id
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE cur.user_id = ? AND cur.id = ? AND se.session_id <> cur.session_id
            AND sessions.ended_local IS NOT NULL AND sessions.deleted_at IS NULL
            AND EXISTS (
                SELECT 1 FROM sets
                WHERE sets.session_exercise_id = se.id AND sets.user_id = se.user_id
                    AND sets.reps IS NOT NULL
            )
        ORDER BY sessions.ended_local DESC, sessions.id DESC, se.position DESC
        LIMIT 1"#,
        user,
        id,
    )
    .fetch_optional(&mut *snapshot)
    .await?;
    let matched = match planned {
        Some(matched) => Some(matched),
        None => {
            sqlx::query_as!(
                Matched,
                r#"SELECT se.id AS "id!", sessions.started_local AS "started_local!",
                    workouts.name AS "workout_name?"
                FROM session_exercises AS cur
                JOIN session_exercises AS se
                    ON se.exercise_id = cur.exercise_id AND se.user_id = cur.user_id
                JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
                LEFT JOIN workouts
                    ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
                WHERE cur.user_id = ? AND cur.id = ? AND se.session_id <> cur.session_id
                    AND sessions.ended_local IS NOT NULL AND sessions.deleted_at IS NULL
                    AND EXISTS (
                        SELECT 1 FROM sets
                        WHERE sets.session_exercise_id = se.id AND sets.user_id = se.user_id
                            AND sets.reps IS NOT NULL
                    )
                ORDER BY sessions.ended_local DESC, sessions.id DESC, se.position DESC
                LIMIT 1"#,
                user,
                id,
            )
            .fetch_optional(&mut *snapshot)
            .await?
        }
    };
    let Some(matched) = matched else {
        return Ok(None);
    };
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", session_exercise_id, set_type, load_g, reps, rpe_x10,
            partial_reps, mini_set_reps, is_extra AS "is_extra: bool", logged_local,
            target_reps_min, target_reps_max, target_rpe_x10, target_backoff_pct,
            target_mini_reps, target_mini_count
        FROM sets
        WHERE user_id = ? AND session_exercise_id = ? AND reps IS NOT NULL
        ORDER BY position"#,
        user,
        matched.id,
    )
    .fetch_all(&mut *snapshot)
    .await?;
    Ok(Some(LastTime {
        started: LocalDateTime::from_millis(matched.started_local),
        source: matched
            .workout_name
            .unwrap_or_else(|| AD_HOC_NAME.to_owned()),
        sets: sets_of(rows)?,
    }))
}

/// The finished Sets of one of the user's Exercises that
/// [`best`](domain::history::best) needs: of those with full reps, the
/// heaviest of each Set Type, reps and RPE, the most recently logged on a tie.
/// Deleted Sessions don't count.
pub async fn best_candidates(
    pool: &Pool,
    user: UserId,
    exercise: ExerciseId,
) -> Result<Vec<Set>, Error> {
    let (user, exercise) = (user.get(), exercise.get());
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", session_exercise_id AS "session_exercise_id!",
            set_type AS "set_type!", load_g, reps, rpe_x10, partial_reps, mini_set_reps,
            is_extra AS "is_extra!: bool", logged_local, target_reps_min, target_reps_max,
            target_rpe_x10, target_backoff_pct, target_mini_reps, target_mini_count
        FROM (
            SELECT sets.id, sets.session_exercise_id, sets.set_type, sets.load_g, sets.reps,
                sets.rpe_x10, sets.partial_reps, sets.mini_set_reps, sets.is_extra,
                sets.logged_local, sets.target_reps_min, sets.target_reps_max,
                sets.target_rpe_x10, sets.target_backoff_pct, sets.target_mini_reps,
                sets.target_mini_count,
                row_number() OVER (
                    PARTITION BY sets.set_type, sets.reps, sets.rpe_x10
                    ORDER BY sets.load_g DESC, sets.logged_local DESC, sets.id DESC
                ) AS place
            FROM session_exercises AS se
            JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
            JOIN sets ON sets.session_exercise_id = se.id AND sets.user_id = se.user_id
            WHERE se.user_id = ? AND se.exercise_id = ? AND sessions.ended_local IS NOT NULL
                AND sessions.deleted_at IS NULL AND sets.reps > 0
        )
        WHERE place = 1
        ORDER BY id"#,
        user,
        exercise,
    )
    .fetch_all(pool)
    .await?;
    sets_of(rows)
}

struct Done {
    id: i64,
    session_id: i64,
    started_local: i64,
    workout_name: Option<String>,
}

/// Every finished Session in which the user did one of their Exercises, most
/// recently started first, with its filled-in Sets of that Exercise in order.
/// A Session that did it more than once lists each Session Exercise's Sets in
/// turn, and one with no filled-in Set of it isn't listed. Deleted Sessions
/// don't count. Empty if the user has no such Exercise.
pub async fn past_sessions(
    pool: &Pool,
    user: UserId,
    exercise: ExerciseId,
) -> Result<Vec<PastSession>, Error> {
    let (user, exercise) = (user.get(), exercise.get());
    let mut snapshot = pool.begin().await?;
    let done = sqlx::query_as!(
        Done,
        r#"SELECT se.id AS "id!", sessions.id AS "session_id!",
            sessions.started_local AS "started_local!", workouts.name AS "workout_name?"
        FROM session_exercises AS se
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        LEFT JOIN workouts
            ON workouts.id = sessions.workout_id AND workouts.user_id = sessions.user_id
        WHERE se.user_id = ? AND se.exercise_id = ? AND sessions.ended_local IS NOT NULL
            AND sessions.deleted_at IS NULL
        ORDER BY sessions.started_local DESC, sessions.id DESC, se.position"#,
        user,
        exercise,
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT sets.id AS "id!", sets.session_exercise_id, sets.set_type, sets.load_g,
            sets.reps, sets.rpe_x10, sets.partial_reps, sets.mini_set_reps,
            sets.is_extra AS "is_extra: bool", sets.logged_local, sets.target_reps_min,
            sets.target_reps_max, sets.target_rpe_x10, sets.target_backoff_pct,
            sets.target_mini_reps, sets.target_mini_count
        FROM session_exercises AS se
        JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
        JOIN sets ON sets.session_exercise_id = se.id AND sets.user_id = se.user_id
        WHERE se.user_id = ? AND se.exercise_id = ? AND sessions.ended_local IS NOT NULL
            AND sessions.deleted_at IS NULL AND sets.reps IS NOT NULL
        ORDER BY sets.session_exercise_id, sets.position"#,
        user,
        exercise,
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let mut sets: HashMap<SessionExerciseId, Vec<Set>> = HashMap::new();
    for row in rows {
        let (session_exercise, set) = row.set()?;
        sets.entry(session_exercise).or_default().push(set);
    }
    let mut past: Vec<PastSession> = Vec::new();
    for found in done {
        let id = SessionId::new(found.session_id);
        let mut done_here = sets
            .remove(&SessionExerciseId::new(found.id))
            .unwrap_or_default();
        match past.last_mut() {
            Some(last) if last.id == id => last.sets.append(&mut done_here),
            _ => past.push(PastSession {
                id,
                started: LocalDateTime::from_millis(found.started_local),
                source: found.workout_name.unwrap_or_else(|| AD_HOC_NAME.to_owned()),
                sets: done_here,
            }),
        }
    }
    past.retain(|session| !session.sets.is_empty());
    Ok(past)
}

struct LastDone {
    exercise_id: i64,
    started_local: i64,
}

/// When each of the user's Exercises was last done: the start of the most
/// recently started finished Session with a filled-in Set of it. Exercises
/// never done aren't listed. Deleted Sessions don't count.
pub async fn last_done(
    pool: &Pool,
    user: UserId,
) -> Result<BTreeMap<ExerciseId, LocalDateTime>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        LastDone,
        r#"SELECT se.exercise_id AS "exercise_id!",
            max(sessions.started_local) AS "started_local!: i64"
        FROM sessions
        JOIN session_exercises AS se
            ON se.session_id = sessions.id AND se.user_id = sessions.user_id
        WHERE sessions.user_id = ? AND sessions.ended_local IS NOT NULL
            AND sessions.deleted_at IS NULL
            AND EXISTS (
                SELECT 1 FROM sets
                WHERE sets.session_exercise_id = se.id AND sets.user_id = se.user_id
                    AND sets.reps IS NOT NULL
            )
        GROUP BY se.exercise_id"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            (
                ExerciseId::new(row.exercise_id),
                LocalDateTime::from_millis(row.started_local),
            )
        })
        .collect())
}

struct Candidate {
    exercise_id: i64,
    id: i64,
    session_exercise_id: i64,
    set_type: String,
    load_g: Option<i64>,
    reps: Option<i64>,
    rpe_x10: Option<i64>,
    partial_reps: Option<i64>,
    mini_set_reps: Option<String>,
    is_extra: bool,
    logged_local: Option<i64>,
    target_reps_min: Option<i64>,
    target_reps_max: Option<i64>,
    target_rpe_x10: Option<i64>,
    target_backoff_pct: Option<i64>,
    target_mini_reps: Option<i64>,
    target_mini_count: Option<i64>,
}

/// [`best_candidates`] for each of the user's Exercises at once. Exercises
/// never done aren't listed.
pub async fn all_best_candidates(
    pool: &Pool,
    user: UserId,
) -> Result<BTreeMap<ExerciseId, Vec<Set>>, Error> {
    let user = user.get();
    let rows = sqlx::query_as!(
        Candidate,
        r#"SELECT exercise_id AS "exercise_id!", id AS "id!",
            session_exercise_id AS "session_exercise_id!", set_type AS "set_type!", load_g,
            reps, rpe_x10, partial_reps, mini_set_reps, is_extra AS "is_extra!: bool",
            logged_local, target_reps_min, target_reps_max, target_rpe_x10,
            target_backoff_pct, target_mini_reps, target_mini_count
        FROM (
            SELECT se.exercise_id, sets.id, sets.session_exercise_id, sets.set_type,
                sets.load_g, sets.reps, sets.rpe_x10, sets.partial_reps, sets.mini_set_reps,
                sets.is_extra, sets.logged_local, sets.target_reps_min, sets.target_reps_max,
                sets.target_rpe_x10, sets.target_backoff_pct, sets.target_mini_reps,
                sets.target_mini_count,
                row_number() OVER (
                    PARTITION BY se.exercise_id, sets.set_type, sets.reps, sets.rpe_x10
                    ORDER BY sets.load_g DESC, sets.logged_local DESC, sets.id DESC
                ) AS place
            FROM sessions
            JOIN session_exercises AS se
                ON se.session_id = sessions.id AND se.user_id = sessions.user_id
            JOIN sets ON sets.session_exercise_id = se.id AND sets.user_id = se.user_id
            WHERE sessions.user_id = ? AND sessions.ended_local IS NOT NULL
                AND sessions.deleted_at IS NULL AND sets.reps > 0
        )
        WHERE place = 1
        ORDER BY id"#,
        user,
    )
    .fetch_all(pool)
    .await?;
    let mut candidates: BTreeMap<ExerciseId, Vec<Set>> = BTreeMap::new();
    for candidate in rows {
        let exercise = ExerciseId::new(candidate.exercise_id);
        let row = Row {
            id: candidate.id,
            session_exercise_id: candidate.session_exercise_id,
            set_type: candidate.set_type,
            load_g: candidate.load_g,
            reps: candidate.reps,
            rpe_x10: candidate.rpe_x10,
            partial_reps: candidate.partial_reps,
            mini_set_reps: candidate.mini_set_reps,
            is_extra: candidate.is_extra,
            logged_local: candidate.logged_local,
            target_reps_min: candidate.target_reps_min,
            target_reps_max: candidate.target_reps_max,
            target_rpe_x10: candidate.target_rpe_x10,
            target_backoff_pct: candidate.target_backoff_pct,
            target_mini_reps: candidate.target_mini_reps,
            target_mini_count: candidate.target_mini_count,
        };
        let (_, set) = row.set()?;
        candidates.entry(exercise).or_default().push(set);
    }
    Ok(candidates)
}

fn sets_of(rows: Vec<Row>) -> Result<Vec<Set>, Error> {
    rows.into_iter()
        .map(|row| row.set().map(|(_, set)| set))
        .collect()
}
