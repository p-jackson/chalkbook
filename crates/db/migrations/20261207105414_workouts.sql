CREATE TABLE workouts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    next_workout_id INTEGER,
    archived_at INTEGER,
    UNIQUE (id, user_id),
    FOREIGN KEY (next_workout_id, user_id) REFERENCES workouts (id, user_id)
) STRICT;

CREATE UNIQUE INDEX workouts_user_id_name ON workouts (user_id, name COLLATE NOCASE);
CREATE INDEX workouts_next_workout_id ON workouts (next_workout_id, user_id);

CREATE TABLE planned_exercises (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    workout_id INTEGER NOT NULL,
    exercise_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    UNIQUE (id, user_id),
    UNIQUE (workout_id, position),
    FOREIGN KEY (workout_id, user_id) REFERENCES workouts (id, user_id) ON DELETE CASCADE,
    FOREIGN KEY (exercise_id, user_id) REFERENCES exercises (id, user_id)
) STRICT;

CREATE INDEX planned_exercises_workout_id ON planned_exercises (workout_id, user_id);
CREATE INDEX planned_exercises_exercise_id ON planned_exercises (exercise_id, user_id);

CREATE TABLE planned_sets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    planned_exercise_id INTEGER NOT NULL,
    position INTEGER NOT NULL,
    set_type TEXT NOT NULL CHECK (set_type IN ('straight', 'backoff', 'myo_rep', 'to_failure')),
    target_reps_min INTEGER CHECK (target_reps_min BETWEEN 1 AND 99),
    target_reps_max INTEGER CHECK (target_reps_max BETWEEN 1 AND 99),
    target_rpe_x10 INTEGER CHECK (target_rpe_x10 BETWEEN 60 AND 100 AND target_rpe_x10 % 5 = 0),
    target_backoff_pct INTEGER CHECK (target_backoff_pct BETWEEN 1 AND 100),
    target_mini_reps INTEGER CHECK (target_mini_reps BETWEEN 1 AND 99),
    target_mini_count INTEGER CHECK (target_mini_count BETWEEN 1 AND 99),
    UNIQUE (planned_exercise_id, position),
    FOREIGN KEY (planned_exercise_id, user_id)
        REFERENCES planned_exercises (id, user_id) ON DELETE CASCADE,
    CHECK (target_reps_min <= target_reps_max),
    CHECK (set_type <> 'to_failure' OR target_rpe_x10 IS NULL),
    CHECK (set_type = 'backoff' OR target_backoff_pct IS NULL),
    CHECK (set_type = 'myo_rep' OR (target_mini_reps IS NULL AND target_mini_count IS NULL))
) STRICT;

CREATE INDEX planned_sets_planned_exercise_id ON planned_sets (planned_exercise_id, user_id);
