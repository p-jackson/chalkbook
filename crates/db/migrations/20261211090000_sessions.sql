CREATE TABLE sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    workout_id INTEGER,
    created_at INTEGER NOT NULL,
    started_local INTEGER,
    ended_local INTEGER,
    deleted_at INTEGER,
    UNIQUE (id, user_id),
    FOREIGN KEY (workout_id, user_id) REFERENCES workouts (id, user_id),
    CHECK (ended_local IS NULL OR (started_local IS NOT NULL AND started_local <= ended_local))
) STRICT;

CREATE INDEX sessions_user_id_ended_local ON sessions (user_id, ended_local);
CREATE INDEX sessions_workout_id ON sessions (workout_id, user_id);
CREATE UNIQUE INDEX sessions_one_unfinished_per_user ON sessions (user_id)
    WHERE ended_local IS NULL AND deleted_at IS NULL;

CREATE TABLE session_exercises (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    session_id INTEGER NOT NULL,
    planned_exercise_id INTEGER,
    exercise_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    UNIQUE (id, user_id),
    UNIQUE (session_id, position),
    FOREIGN KEY (session_id, user_id) REFERENCES sessions (id, user_id) ON DELETE CASCADE,
    FOREIGN KEY (planned_exercise_id, user_id) REFERENCES planned_exercises (id, user_id),
    FOREIGN KEY (exercise_id, user_id) REFERENCES exercises (id, user_id)
) STRICT;

CREATE INDEX session_exercises_session_id ON session_exercises (session_id, user_id);
CREATE INDEX session_exercises_planned_exercise_id
    ON session_exercises (planned_exercise_id, user_id);
CREATE INDEX session_exercises_exercise_id ON session_exercises (exercise_id, user_id);

CREATE TABLE sets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    session_exercise_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    set_type TEXT NOT NULL CHECK (set_type IN ('straight', 'backoff', 'myo_rep', 'to_failure')),
    load_g INTEGER CHECK (load_g > 0),
    reps INTEGER CHECK (reps >= 0),
    rpe_x10 INTEGER CHECK (rpe_x10 BETWEEN 60 AND 100 AND rpe_x10 % 5 = 0),
    partial_reps INTEGER CHECK (partial_reps >= 0),
    mini_set_reps TEXT CHECK (json_valid(mini_set_reps) AND json_type(mini_set_reps) = 'array'),
    is_extra INTEGER NOT NULL CHECK (is_extra IN (0, 1)),
    logged_local INTEGER,
    target_reps_min INTEGER CHECK (target_reps_min BETWEEN 1 AND 99),
    target_reps_max INTEGER CHECK (target_reps_max BETWEEN 1 AND 99),
    target_rpe_x10 INTEGER CHECK (target_rpe_x10 BETWEEN 60 AND 100 AND target_rpe_x10 % 5 = 0),
    target_backoff_pct INTEGER CHECK (target_backoff_pct BETWEEN 1 AND 100),
    target_mini_reps INTEGER CHECK (target_mini_reps BETWEEN 1 AND 99),
    target_mini_count INTEGER CHECK (target_mini_count BETWEEN 1 AND 99),
    UNIQUE (session_exercise_id, position),
    FOREIGN KEY (session_exercise_id, user_id)
        REFERENCES session_exercises (id, user_id) ON DELETE CASCADE,
    CHECK ((reps IS NULL) = (logged_local IS NULL)),
    CHECK (target_reps_min <= target_reps_max),
    CHECK (set_type <> 'to_failure' OR (rpe_x10 IS NULL AND target_rpe_x10 IS NULL)),
    CHECK (set_type = 'to_failure' OR partial_reps IS NULL),
    CHECK (set_type = 'backoff' OR target_backoff_pct IS NULL),
    CHECK (
        set_type = 'myo_rep'
        OR (mini_set_reps IS NULL AND target_mini_reps IS NULL AND target_mini_count IS NULL)
    )
) STRICT;

CREATE INDEX sets_session_exercise_id ON sets (session_exercise_id, user_id);
