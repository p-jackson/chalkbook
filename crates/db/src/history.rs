use domain::{
    history::LastTime,
    model::{ExerciseId, LocalDateTime, SessionExerciseId, UserId},
    session::{AD_HOC_NAME, Set},
};

use sqlx::SqliteConnection;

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

pub(crate) async fn filled_in_last_time(
    conn: &mut SqliteConnection,
    user: i64,
    planned_exercise: i64,
) -> Result<usize, Error> {
    let filled_in = sqlx::query_scalar!(
        r#"SELECT count(*) AS "filled_in!: i64" FROM sets
        WHERE user_id = ?1 AND reps IS NOT NULL AND session_exercise_id = (
            SELECT se.id FROM session_exercises AS se
            JOIN sessions ON sessions.id = se.session_id AND sessions.user_id = se.user_id
            WHERE se.user_id = ?1 AND se.planned_exercise_id = ?2
                AND sessions.ended_local IS NOT NULL AND sessions.deleted_at IS NULL
                AND EXISTS (
                    SELECT 1 FROM sets
                    WHERE sets.session_exercise_id = se.id AND sets.user_id = se.user_id
                        AND sets.reps IS NOT NULL
                )
            ORDER BY sessions.ended_local DESC, sessions.id DESC, se.position DESC
            LIMIT 1
        )"#,
        user,
        planned_exercise,
    )
    .fetch_one(conn)
    .await?;
    Ok(usize::try_from(filled_in).unwrap_or(0))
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

fn sets_of(rows: Vec<Row>) -> Result<Vec<Set>, Error> {
    rows.into_iter()
        .map(|row| row.set().map(|(_, set)| set))
        .collect()
}
