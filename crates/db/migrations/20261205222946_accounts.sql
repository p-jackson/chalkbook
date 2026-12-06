CREATE TABLE users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    email TEXT NOT NULL CHECK (email <> ''),
    password_hash TEXT NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    created_at INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX users_email ON users (email COLLATE NOCASE);

CREATE TABLE invites (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code_hash BLOB NOT NULL UNIQUE CHECK (length(code_hash) = 32),
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL CHECK (expires_at > created_at),
    used_at INTEGER,
    used_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    CHECK (used_by_user_id IS NULL OR used_at IS NOT NULL)
) STRICT;

CREATE INDEX invites_used_by_user_id ON invites (used_by_user_id);

CREATE TABLE logins (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash BLOB NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    extended_at INTEGER NOT NULL,
    CHECK (created_at <= extended_at AND extended_at < expires_at)
) STRICT;

CREATE INDEX logins_user_id ON logins (user_id);
