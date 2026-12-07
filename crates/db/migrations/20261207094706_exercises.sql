CREATE TABLE exercises (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    load_step_g INTEGER CHECK (load_step_g > 0),
    archived_at INTEGER,
    UNIQUE (id, user_id)
) STRICT;

CREATE UNIQUE INDEX exercises_user_id_name ON exercises (user_id, name COLLATE NOCASE);
