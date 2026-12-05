-- Accounts: users, the invites they sign up with, and their Logins (Auth and
-- sign-up, #14; Database schema and migration conventions, #18).
--
-- Times are `Instant`s: UTC milliseconds from our Clock (ADR 0008).

CREATE TABLE users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Trimmed and lowercased in Rust before it gets here; `+` tags kept.
    email TEXT NOT NULL CHECK (email <> ''),
    -- The Argon2id PHC string, which carries its own parameters.
    password_hash TEXT NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    created_at INTEGER NOT NULL
) STRICT;

-- One account per address, whatever its case.
CREATE UNIQUE INDEX users_email ON users (email COLLATE NOCASE);

-- Minted by the admin, not owned by a user, so no user_id. Only the code's
-- SHA-256 is stored.
CREATE TABLE invites (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code_hash BLOB NOT NULL UNIQUE CHECK (length(code_hash) = 32),
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL CHECK (expires_at > created_at),
    used_at INTEGER,
    -- Cleared if that user is deleted, but the invite stays used.
    used_by_user_id INTEGER REFERENCES users (id) ON DELETE SET NULL,
    CHECK (used_by_user_id IS NULL OR used_at IS NOT NULL)
) STRICT;

CREATE INDEX invites_used_by_user_id ON invites (used_by_user_id);

-- The auth record: one per signed-in browser. Never called a session, which
-- means training. Topcoat holds the token in a cookie; only its SHA-256 is here.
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
