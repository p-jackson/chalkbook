use std::{collections::BTreeMap, fmt};

use domain::{
    account::Email,
    clock,
    exercise::ExerciseName,
    invite::{INVITE_LIFETIME, InviteCode},
    model::{ExerciseId, Instant, Kg, UserId},
};
use serde::Serialize;

/// The fixed "now" every fixture dates from: 2026-01-05T09:00:00Z, a Monday. The
/// same instant as the e2e server's frozen clock (`FROZEN_NOW` in
/// `e2e/fixtures.ts`) and the in-process tests' `NOW`.
pub const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

/// Every fixture user's password.
pub const PASSWORD: &str = "fixture-password";

/// An Argon2id hash of [`PASSWORD`] with the cheapest parameters (8 KiB, 1
/// iteration, 1 lane), so logging in as a fixture user is fast. Precomputed so
/// `fixtures` doesn't need `web`'s hashing; `web`'s tests check it's right.
pub const PASSWORD_HASH: &str =
    "$argon2id$v=19$m=8,t=1,p=1$Zml4dHVyZS1zYWx0LTE2Yg$fB+4LmsLAUW7HGlB3bvePuR/E2xw6FXexY/yTr0rwPI";

/// The domain every fixture user's email is at: `<user>@example.test`.
pub const EMAIL_DOMAIN: &str = "example.test";

/// What state an invite in a fixture is in at [`Fixture::at`]'s "now".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InviteState {
    /// Created today, usable.
    Unused,
    /// Created yesterday and used by the fixture's user.
    Used,
    /// Created 15 days ago, so it expired yesterday.
    Expired,
}

/// Whether an Exercise in a fixture is in the user's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseState {
    Active,
    /// Archived at [`Fixture::at`]'s "now".
    Archived,
}

/// A state to load: a user, and things around them.
///
/// A fixture describes a state relative to a fixed "now" and loads it under a
/// user name it's given, so many fixtures can share one database. It writes
/// only through `db::` functions, never raw SQL, in a single write transaction,
/// and returns a [`Handle`] with the ids and credentials a test needs. The named
/// fixtures are in [`ALL`], and `chalkbook fixtures load <name> --db <file>
/// --user <name>` loads one and prints its handle as JSON.
#[derive(Clone, Debug)]
pub struct Fixture {
    now: Instant,
    user: Option<String>,
    invites: Vec<(String, InviteState)>,
    exercises: Vec<(String, Option<Kg>, ExerciseState)>,
}

impl Fixture {
    /// An empty fixture whose dates count from `now`.
    pub fn at(now: Instant) -> Self {
        Self {
            now,
            user: None,
            invites: Vec::new(),
            exercises: Vec::new(),
        }
    }

    /// The user everything belongs to, with the email `<name>@example.test`
    /// and the password [`PASSWORD`]. Every fixture has one.
    #[must_use]
    pub fn user(mut self, name: &str) -> Self {
        self.user = Some(name.to_owned());
        self
    }

    /// An invite in `state`, whose code the handle lists under `label`.
    #[must_use]
    pub fn invite(mut self, label: &str, state: InviteState) -> Self {
        self.invites.push((label.to_owned(), state));
        self
    }

    /// An Exercise of the user's, whose id the handle lists under `name`.
    #[must_use]
    pub fn exercise(mut self, name: &str, load_step: Option<Kg>, state: ExerciseState) -> Self {
        self.exercises.push((name.to_owned(), load_step, state));
        self
    }

    /// Writes the fixture to `pool` in one transaction.
    pub async fn load(self, pool: &db::Pool) -> Result<Handle, Error> {
        let name = self.user.ok_or(Error::NoUser)?;
        let email = Email::parse(&format!("{name}@{EMAIL_DOMAIN}"))
            .map_err(|_| Error::InvalidUserName(name.clone()))?;

        let mut tx = db::write_tx(pool).await?;
        let user = match db::users::create(&mut tx, &email, PASSWORD_HASH, self.now).await? {
            db::users::NewUser::Created(user) => user,
            db::users::NewUser::EmailTaken => return Err(Error::UserExists(name)),
        };
        let mut invites = BTreeMap::new();
        for (label, state) in self.invites {
            let day = std::time::Duration::from_hours(24);
            let created_at = match state {
                InviteState::Unused => self.now,
                InviteState::Used => clock::before(self.now, day),
                InviteState::Expired => clock::before(self.now, INVITE_LIFETIME + day),
            };
            let (id, code) = create_invite(&mut tx, created_at).await?;
            if state == InviteState::Used {
                db::invites::use_up(&mut tx, id, user, self.now).await?;
            }
            invites.insert(label, code.to_string());
        }
        let mut exercises = BTreeMap::new();
        for (name, load_step, state) in self.exercises {
            let id = create_exercise(&mut tx, user, &name, load_step).await?;
            if state == ExerciseState::Archived {
                db::exercises::archive(&mut tx, user, id, self.now).await?;
            }
            exercises.insert(name, id.get());
        }
        tx.commit().await?;

        Ok(Handle {
            user: UserHandle {
                id: user.get(),
                name,
                email: email.to_string(),
                password: PASSWORD,
            },
            invites,
            exercises,
        })
    }
}

/// Creates an invite nobody has used, dated from `now`, and returns its code.
/// Unlike a [`Fixture`] it makes no user, so it can't clash with one. Printed as
/// JSON by `chalkbook fixtures invite`.
pub async fn unused_invite(pool: &db::Pool, now: Instant) -> Result<InviteCode, Error> {
    let mut tx = db::write_tx(pool).await?;
    let (_, code) = create_invite(&mut tx, now).await?;
    tx.commit().await?;
    Ok(code)
}

/// What a test needs to know about a loaded fixture. Printed as JSON by
/// `chalkbook fixtures load`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Handle {
    pub user: UserHandle,
    /// Invite codes by the label they were given.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub invites: BTreeMap<String, String>,
    /// Exercise ids by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub exercises: BTreeMap<String, i64>,
}

impl Handle {
    pub fn user_id(&self) -> UserId {
        UserId::new(self.user.id)
    }
}

/// The fixture's user and how to log in as them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UserHandle {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub password: &'static str,
}

/// A fixture with a name, for the CLI and Playwright.
pub struct Named {
    pub name: &'static str,
    /// What it holds, for `--help` and error messages.
    pub description: &'static str,
    /// Builds the fixture for a user name, dated from `now`.
    pub build: fn(now: Instant, user: &str) -> Fixture,
}

/// Every named fixture.
pub const ALL: &[Named] = &[
    Named {
        name: "user",
        description: "a user with nothing else",
        build: |now, user| Fixture::at(now).user(user),
    },
    Named {
        name: "invites",
        description: "a user and three invites: `unused`, `used` (by that user) and `expired`",
        build: |now, user| {
            Fixture::at(now)
                .user(user)
                .invite("unused", InviteState::Unused)
                .invite("used", InviteState::Used)
                .invite("expired", InviteState::Expired)
        },
    },
    Named {
        name: "exercises",
        description: "a user with the Exercises Bench Press (Load Step 1.25), Pull-Up (no Load Step) and Squat (1.25), and Good Morning archived",
        build: |now, user| {
            let barbell = Kg::from_grams(1_250);
            Fixture::at(now)
                .user(user)
                .exercise("Bench Press", barbell, ExerciseState::Active)
                .exercise("Pull-Up", None, ExerciseState::Active)
                .exercise("Squat", barbell, ExerciseState::Active)
                .exercise("Good Morning", barbell, ExerciseState::Archived)
        },
    },
];

/// The named fixture called `name`.
pub fn find(name: &str) -> Option<&'static Named> {
    ALL.iter().find(|named| named.name == name)
}

/// Why a fixture couldn't be loaded.
#[derive(Debug)]
pub enum Error {
    /// The fixture has no [`Fixture::user`].
    NoUser,
    /// The name doesn't make an email address.
    InvalidUserName(String),
    /// A user with that name was already loaded into this database.
    UserExists(String),
    /// The Exercise's name is blank, too long, or in the fixture twice.
    InvalidExerciseName(String),
    Random(getrandom::Error),
    Db(db::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoUser => f.write_str("the fixture has no user"),
            Self::InvalidUserName(name) => {
                write!(
                    f,
                    "`{name}` can't be a user name: `{name}@{EMAIL_DOMAIN}` isn't an email address"
                )
            }
            Self::UserExists(name) => {
                write!(
                    f,
                    "a user named `{name}` is already in this database: pick another name"
                )
            }
            Self::InvalidExerciseName(name) => write!(
                f,
                "`{name}` can't be an Exercise's name: it's blank, too long or already used"
            ),
            Self::Random(error) => write!(f, "couldn't generate an invite code: {error}"),
            Self::Db(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Db(error) => Some(error),
            Self::Random(error) => Some(error),
            Self::NoUser
            | Self::InvalidUserName(_)
            | Self::UserExists(_)
            | Self::InvalidExerciseName(_) => None,
        }
    }
}

impl From<db::Error> for Error {
    fn from(error: db::Error) -> Self {
        Self::Db(error)
    }
}

async fn create_invite(
    tx: &mut db::WriteTx,
    created_at: Instant,
) -> Result<(db::invites::InviteId, InviteCode), Error> {
    let code = random_code()?;
    let expires_at = clock::after(created_at, INVITE_LIFETIME);
    let id = db::invites::create(tx, &code.hash(), created_at, expires_at).await?;
    Ok((id, code))
}

async fn create_exercise(
    tx: &mut db::WriteTx,
    user: UserId,
    name: &str,
    load_step: Option<Kg>,
) -> Result<ExerciseId, Error> {
    let invalid = || Error::InvalidExerciseName(name.to_owned());
    let parsed = ExerciseName::parse(name).map_err(|_| invalid())?;
    match db::exercises::create(tx, user, &parsed, load_step).await? {
        db::exercises::NewExercise::Created(id) => Ok(id),
        db::exercises::NewExercise::NameTaken(_) => Err(invalid()),
    }
}

fn random_code() -> Result<InviteCode, Error> {
    let mut bytes = [0; 5];
    getrandom::fill(&mut bytes).map_err(Error::Random)?;
    Ok(InviteCode::from_bytes(bytes))
}
