use std::{collections::BTreeMap, fmt, num::NonZeroU8};

use domain::{
    account::Email,
    clock,
    exercise::ExerciseName,
    invite::{INVITE_LIFETIME, InviteCode},
    model::{
        ExerciseId, Instant, Kg, LocalDateTime, PlannedExerciseId, Rpe, SessionExerciseId,
        SessionId, SetId, UserId, WorkoutId,
    },
    planned_set::{RepRange, Targets},
    session::{self, Done},
    workout::WorkoutName,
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

/// The browser's offset from UTC, in minutes, that fixture Sessions are timed
/// for: Pacific/Auckland's at [`NOW`], the zone Playwright's browsers are in
/// (`e2e/playwright.config.ts`). In-process tests send it as the `utc_offset`
/// cookie.
pub const UTC_OFFSET_MINUTES: i64 = 13 * 60;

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

/// The sets planned for one Exercise of a fixture's Workout, by its name.
pub type PlannedFor = (&'static str, Vec<Targets>);

/// Where a fixture's Session is in its life, in minutes before the local "now"
/// that [`UTC_OFFSET_MINUTES`] gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionState {
    NotStarted,
    InProgress { started: i64 },
    Finished { started: i64, ended: i64 },
}

/// One Set of a fixture's Session: empty, or what was done and how many
/// minutes before the local "now" it was filled in.
pub type LoggedSet = Option<(Done, i64)>;

/// The Sets done of one Exercise in a fixture's Session, by its name.
pub type DoneFor = (&'static str, Vec<LoggedSet>);

/// The Sets done of one Planned Exercise in a fixture's Session, by the name
/// of its Workout and then of its Exercise.
pub type PlannedDoneFor = (&'static str, &'static str, Vec<LoggedSet>);

#[derive(Clone, Debug)]
struct SessionPlan {
    label: String,
    state: SessionState,
    contents: SessionContents,
}

#[derive(Clone, Debug)]
enum SessionContents {
    Exercises(Vec<(Option<&'static str>, &'static str, Vec<LoggedSet>)>),
    Begun {
        workout: &'static str,
        sets: Vec<Vec<LoggedSet>>,
    },
}

#[derive(Clone, Debug)]
struct WorkoutState {
    name: String,
    next: Option<String>,
    planned: Vec<PlannedFor>,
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
    workouts: Vec<WorkoutState>,
    sessions: Vec<SessionPlan>,
}

impl Fixture {
    /// An empty fixture whose dates count from `now`.
    pub fn at(now: Instant) -> Self {
        Self {
            now,
            user: None,
            invites: Vec::new(),
            exercises: Vec::new(),
            workouts: Vec::new(),
            sessions: Vec::new(),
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

    /// A Workout of the user's, whose id the handle lists under `name`. It plans
    /// Exercises the fixture has, and `next` names one of its Workouts.
    #[must_use]
    pub fn workout(mut self, name: &str, next: Option<&str>, planned: Vec<PlannedFor>) -> Self {
        self.workouts.push(WorkoutState {
            name: name.to_owned(),
            next: next.map(str::to_owned),
            planned,
        });
        self
    }

    /// An ad hoc Session of the user's, whose id the handle lists under
    /// `label`. Its exercises are ones the fixture has, each with its Sets in
    /// order. At most one may be unfinished, and it must come last. Finishing
    /// drops a finished one's empty Sets.
    #[must_use]
    pub fn session(mut self, label: &str, state: SessionState, exercises: Vec<DoneFor>) -> Self {
        self.sessions.push(SessionPlan {
            label: label.to_owned(),
            state,
            contents: SessionContents::Exercises(
                exercises
                    .into_iter()
                    .map(|(exercise, sets)| (None, exercise, sets))
                    .collect(),
            ),
        });
        self
    }

    /// Like [`session`](Self::session), but each exercise is copied from the
    /// first Planned Exercise of that Exercise in a Workout the fixture has,
    /// with a Set per Planned Set carrying its targets. The Session itself is
    /// still ad hoc. Sets done beyond the plan are added after it.
    #[must_use]
    pub fn planned_session(
        mut self,
        label: &str,
        state: SessionState,
        exercises: Vec<PlannedDoneFor>,
    ) -> Self {
        self.sessions.push(SessionPlan {
            label: label.to_owned(),
            state,
            contents: SessionContents::Exercises(
                exercises
                    .into_iter()
                    .map(|(workout, exercise, sets)| (Some(workout), exercise, sets))
                    .collect(),
            ),
        });
        self
    }

    /// A Session of the user's begun from the fixture's Workout called
    /// `workout`, as Begin makes it, whose id the handle lists under `label`.
    /// `sets` fills in the Sets of each of its Planned Exercises in order,
    /// adding Sets past its boxes.
    #[must_use]
    pub fn begun(
        mut self,
        label: &str,
        workout: &'static str,
        state: SessionState,
        sets: Vec<Vec<LoggedSet>>,
    ) -> Self {
        self.sessions.push(SessionPlan {
            label: label.to_owned(),
            state,
            contents: SessionContents::Begun { workout, sets },
        });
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
        let (workouts, planned) =
            create_workouts(&mut tx, user, &self.workouts, &exercises).await?;
        let mut sessions = BTreeMap::new();
        for plan in &self.sessions {
            let found = Found {
                exercises: &exercises,
                workouts: &workouts,
                planned: &planned,
            };
            let id = create_session(&mut tx, user, self.now, plan, found).await?;
            sessions.insert(plan.label.clone(), id.get());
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
            workouts,
            sessions,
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
    /// Workout ids by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub workouts: BTreeMap<String, i64>,
    /// Session ids by the label they were given.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sessions: BTreeMap<String, i64>,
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
    Named {
        name: "workouts",
        description: "a user with the Workouts Powerlifting Day 1 and Day 2, each followed by the other, and Arms, which repeats; between them they plan every Set Type. Dip is in no Workout, and Good Morning is archived",
        build: workouts,
    },
    Named {
        name: "finished-session",
        description: "a user with the Exercises Bench Press, Pull-Up and Squat (Good Morning archived), and the ad hoc Session `yesterday`: two Squat Sets, finished",
        build: |now, user| finished_yesterday(exercises_for_sessions(now, user)),
    },
    Named {
        name: "session-in-progress",
        description: "finished-session plus the ad hoc Session `today`, started 30 minutes ago: Squat with one of two Sets filled in, and Bench Press with one empty Set",
        build: in_progress,
    },
    Named {
        name: "session-history",
        description: "session-in-progress plus the ad hoc Session `last-month`, finished 10 days ago in December: three Bench Press Sets",
        build: history,
    },
    Named {
        name: "session-left-open",
        description: "a user with the Exercises of finished-session and the ad hoc Session `today`, started 6 hours ago: Squat with two Sets filled in, the last 5 hours ago, and one empty",
        build: left_open,
    },
    Named {
        name: "logging-with-history",
        description: "workouts plus three Sessions copied from Planned Exercises: `last-time`, finished 3 days ago, with Powerlifting Day 1's Squat (150 × 3 @9 and three Backoffs) and Lat Pulldown (a Myo-rep Set); the ad hoc `yesterday`, one Squat Set of 100 × 8 @7; and `today`, started 30 minutes ago, with Day 1's Squat and Lat Pulldown and Day 2's Deadlift, never done, all empty",
        build: logging_with_history,
    },
    Named {
        name: "set-types-session",
        description: "workouts plus the ad hoc Session `today`, started 30 minutes ago, copied from Planned Exercises: Squat from Powerlifting Day 1 with its top set filled in (150 × 3 @9) and three empty 85% Backoffs, Lat Pulldown's empty Myo-rep Set, and Leg Curl's two empty To Failure Sets from Day 2",
        build: set_types_session,
    },
    Named {
        name: "next-up",
        description: "workouts plus the Session `last`, begun from Powerlifting Day 1 and finished yesterday: five Squat Sets (one past the plan), three Bench Press Sets and one Lat Pulldown Set; so Powerlifting Day 2 is next up",
        build: next_up,
    },
    Named {
        name: "after-ad-hoc",
        description: "next-up plus the ad hoc Session `ad-hoc`, finished two hours ago: one Dip Set; so nothing is next up",
        build: after_ad_hoc,
    },
];

fn workouts(now: Instant, user: &str) -> Fixture {
    let barbell = Kg::from_grams(1_250);
    let top_set = |from, to| Targets::Straight {
        reps: reps(from, to),
        rpe: Rpe::from_tenths(80),
    };
    let backoff = Targets::Backoff {
        reps: reps(4, 6),
        rpe: Rpe::from_tenths(80),
        percent: NonZeroU8::new(85),
    };
    let myo_rep = Targets::MyoRep {
        reps: reps(12, 15),
        rpe: Rpe::from_tenths(90),
        mini_reps: NonZeroU8::new(5),
        mini_count: NonZeroU8::new(4),
    };
    let to_failure = Targets::ToFailure { reps: reps(10, 15) };
    Fixture::at(now)
        .user(user)
        .exercise("Bench Press", barbell, ExerciseState::Active)
        .exercise("Deadlift", barbell, ExerciseState::Active)
        .exercise("Dip", None, ExerciseState::Active)
        .exercise(
            "Dumbbell Curl",
            Kg::from_grams(2_000),
            ExerciseState::Active,
        )
        .exercise("Lat Pulldown", Kg::from_grams(5_000), ExerciseState::Active)
        .exercise("Leg Curl", Kg::from_grams(5_000), ExerciseState::Active)
        .exercise("Squat", barbell, ExerciseState::Active)
        .exercise("Good Morning", barbell, ExerciseState::Archived)
        .workout(
            "Powerlifting Day 1",
            Some("Powerlifting Day 2"),
            vec![
                ("Squat", vec![top_set(1, 3), backoff, backoff, backoff]),
                ("Bench Press", vec![top_set(3, 5); 3]),
                ("Lat Pulldown", vec![myo_rep]),
            ],
        )
        .workout(
            "Powerlifting Day 2",
            Some("Powerlifting Day 1"),
            vec![
                ("Deadlift", vec![top_set(2, 4), backoff, backoff]),
                ("Leg Curl", vec![to_failure; 2]),
            ],
        )
        .workout(
            "Arms",
            Some("Arms"),
            vec![("Dumbbell Curl", vec![top_set(8, 12); 2])],
        )
}

const MINUTES_IN_A_DAY: i64 = 24 * 60;

fn done(load_grams: i64, reps: u16, rpe_tenths: u8) -> Done {
    Done {
        load: Kg::from_grams(load_grams),
        reps: Some(reps),
        rpe: Rpe::from_tenths(rpe_tenths),
        ..Done::EMPTY
    }
}

fn exercises_for_sessions(now: Instant, user: &str) -> Fixture {
    let barbell = Kg::from_grams(1_250);
    Fixture::at(now)
        .user(user)
        .exercise("Bench Press", barbell, ExerciseState::Active)
        .exercise("Pull-Up", None, ExerciseState::Active)
        .exercise("Squat", barbell, ExerciseState::Active)
        .exercise("Good Morning", barbell, ExerciseState::Archived)
}

fn finished_yesterday(fixture: Fixture) -> Fixture {
    let yesterday = |minutes: i64| MINUTES_IN_A_DAY + minutes;
    fixture.session(
        "yesterday",
        SessionState::Finished {
            started: yesterday(60),
            ended: yesterday(15),
        },
        vec![(
            "Squat",
            vec![
                Some((done(100_000, 5, 80), yesterday(50))),
                Some((done(100_000, 5, 85), yesterday(40))),
            ],
        )],
    )
}

fn in_progress(now: Instant, user: &str) -> Fixture {
    started_today(finished_yesterday(exercises_for_sessions(now, user)))
}

fn history(now: Instant, user: &str) -> Fixture {
    let ten_days_ago = |minutes: i64| 10 * MINUTES_IN_A_DAY + minutes;
    let last_month = exercises_for_sessions(now, user).session(
        "last-month",
        SessionState::Finished {
            started: ten_days_ago(90),
            ended: ten_days_ago(30),
        },
        vec![(
            "Bench Press",
            vec![
                Some((done(80_000, 8, 75), ten_days_ago(80))),
                Some((done(80_000, 8, 80), ten_days_ago(65))),
                Some((done(80_000, 7, 90), ten_days_ago(50))),
            ],
        )],
    );
    started_today(finished_yesterday(last_month))
}

fn started_today(fixture: Fixture) -> Fixture {
    fixture.session(
        "today",
        SessionState::InProgress { started: 30 },
        vec![
            ("Squat", vec![Some((done(100_000, 5, 80), 20)), None]),
            ("Bench Press", vec![None]),
        ],
    )
}

fn left_open(now: Instant, user: &str) -> Fixture {
    exercises_for_sessions(now, user).session(
        "today",
        SessionState::InProgress { started: 6 * 60 },
        vec![(
            "Squat",
            vec![
                Some((done(100_000, 5, 80), 5 * 60 + 40)),
                Some((done(100_000, 5, 85), 5 * 60)),
                None,
            ],
        )],
    )
}

fn set_types_session(now: Instant, user: &str) -> Fixture {
    workouts(now, user).planned_session(
        "today",
        SessionState::InProgress { started: 30 },
        vec![
            (
                "Powerlifting Day 1",
                "Squat",
                vec![Some((done(150_000, 3, 90), 20))],
            ),
            ("Powerlifting Day 1", "Lat Pulldown", vec![]),
            ("Powerlifting Day 2", "Leg Curl", vec![]),
        ],
    )
}

fn logging_with_history(now: Instant, user: &str) -> Fixture {
    let three_days_ago = |minutes: i64| 3 * MINUTES_IN_A_DAY + minutes;
    let yesterday = |minutes: i64| MINUTES_IN_A_DAY + minutes;
    let myo_rep = Done {
        mini_sets: vec![5, 4, 4],
        ..done(60_000, 14, 90)
    };
    workouts(now, user)
        .planned_session(
            "last-time",
            SessionState::Finished {
                started: three_days_ago(70),
                ended: three_days_ago(10),
            },
            vec![
                (
                    "Powerlifting Day 1",
                    "Squat",
                    vec![
                        Some((done(150_000, 3, 90), three_days_ago(60))),
                        Some((done(127_500, 5, 80), three_days_ago(55))),
                        Some((done(127_500, 5, 80), three_days_ago(50))),
                        Some((done(127_500, 4, 85), three_days_ago(45))),
                    ],
                ),
                (
                    "Powerlifting Day 1",
                    "Lat Pulldown",
                    vec![Some((myo_rep, three_days_ago(20)))],
                ),
            ],
        )
        .session(
            "yesterday",
            SessionState::Finished {
                started: yesterday(30),
                ended: yesterday(10),
            },
            vec![("Squat", vec![Some((done(100_000, 8, 70), yesterday(20)))])],
        )
        .planned_session(
            "today",
            SessionState::InProgress { started: 30 },
            vec![
                ("Powerlifting Day 1", "Squat", vec![]),
                ("Powerlifting Day 1", "Lat Pulldown", vec![]),
                ("Powerlifting Day 2", "Deadlift", vec![]),
            ],
        )
}

fn next_up(now: Instant, user: &str) -> Fixture {
    let yesterday = |minutes: i64| MINUTES_IN_A_DAY + minutes;
    let at = |minutes: i64, done: Done| Some((done, yesterday(minutes)));
    workouts(now, user).begun(
        "last",
        "Powerlifting Day 1",
        SessionState::Finished {
            started: yesterday(90),
            ended: yesterday(10),
        },
        vec![
            vec![
                at(80, done(150_000, 3, 90)),
                at(75, done(127_500, 5, 80)),
                at(70, done(127_500, 5, 80)),
                at(65, done(127_500, 5, 85)),
                at(60, done(127_500, 4, 90)),
            ],
            vec![
                at(50, done(100_000, 5, 80)),
                at(45, done(100_000, 5, 85)),
                at(40, done(100_000, 4, 90)),
            ],
            vec![at(
                20,
                Done {
                    mini_sets: vec![5, 5, 4],
                    ..done(60_000, 14, 90)
                },
            )],
        ],
    )
}

fn after_ad_hoc(now: Instant, user: &str) -> Fixture {
    next_up(now, user).session(
        "ad-hoc",
        SessionState::Finished {
            started: 3 * 60,
            ended: 2 * 60,
        },
        vec![("Dip", vec![Some((done(20_000, 10, 80), 2 * 60 + 30))])],
    )
}

fn reps(from: u8, to: u8) -> RepRange {
    RepRange::new(NonZeroU8::new(from), NonZeroU8::new(to)).unwrap_or(RepRange::ANY)
}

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
    /// The Workout's name is blank, too long, or in the fixture twice.
    InvalidWorkoutName(String),
    /// A Workout plans an Exercise, or is followed by a Workout, that isn't in
    /// the fixture or is archived. Or a Session does an Exercise that isn't.
    Missing(String),
    /// A Session is unfinished while another already is.
    SecondUnfinished(String),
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
            Self::InvalidWorkoutName(name) => write!(
                f,
                "`{name}` can't be a Workout's name: it's blank, too long or already used"
            ),
            Self::Missing(name) => write!(
                f,
                "a Workout refers to `{name}`, which the fixture can't use"
            ),
            Self::SecondUnfinished(label) => write!(
                f,
                "the Session `{label}` can't be unfinished: another one already is"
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
            | Self::InvalidExerciseName(_)
            | Self::InvalidWorkoutName(_)
            | Self::Missing(_)
            | Self::SecondUnfinished(_) => None,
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

type PlannedExercises = BTreeMap<(String, String), PlannedExerciseId>;

async fn create_workouts(
    tx: &mut db::WriteTx,
    user: UserId,
    states: &[WorkoutState],
    exercises: &BTreeMap<String, i64>,
) -> Result<(BTreeMap<String, i64>, PlannedExercises), Error> {
    let mut workouts = BTreeMap::new();
    let mut planned = PlannedExercises::new();
    for state in states {
        let invalid = || Error::InvalidWorkoutName(state.name.clone());
        let name = WorkoutName::parse(&state.name).map_err(|_| invalid())?;
        let id = match db::workouts::create(tx, user, &name).await? {
            db::workouts::NewWorkout::Created(id) => id,
            db::workouts::NewWorkout::NameTaken(_) => return Err(invalid()),
        };
        for (name, sets) in &state.planned {
            let missing = || Error::Missing((*name).to_owned());
            let exercise = ExerciseId::new(*exercises.get(*name).ok_or_else(missing)?);
            let added = db::planned_exercises::add(tx, user, id, exercise, sets)
                .await?
                .ok_or_else(missing)?;
            planned
                .entry((state.name.clone(), (*name).to_owned()))
                .or_insert(added);
        }
        workouts.insert(state.name.clone(), id.get());
    }
    for state in states {
        if let Some(next) = &state.next {
            let find = |name: &String| {
                let id = workouts.get(name).copied().map(WorkoutId::new);
                id.ok_or_else(|| Error::Missing(name.clone()))
            };
            db::workouts::set_next(tx, user, find(&state.name)?, Some(find(next)?)).await?;
        }
    }
    Ok((workouts, planned))
}

#[derive(Clone, Copy)]
struct Found<'a> {
    exercises: &'a BTreeMap<String, i64>,
    workouts: &'a BTreeMap<String, i64>,
    planned: &'a PlannedExercises,
}

async fn create_session(
    tx: &mut db::WriteTx,
    user: UserId,
    now: Instant,
    plan: &SessionPlan,
    found: Found<'_>,
) -> Result<SessionId, Error> {
    let local_now = session::local_now(now, Some(&UTC_OFFSET_MINUTES.to_string()));
    let minutes_ago =
        |minutes: i64| LocalDateTime::from_millis(local_now.millis() - minutes * 60_000);
    let second = || Error::SecondUnfinished(plan.label.clone());
    let mut filled: Vec<(SessionExerciseId, Vec<SetId>, &[LoggedSet])> = Vec::new();
    let id = match &plan.contents {
        SessionContents::Exercises(exercises) => {
            let id = match db::sessions::create(tx, user, now).await? {
                db::sessions::NewSession::Created(id) => id,
                db::sessions::NewSession::AlreadyUnfinished(_) => return Err(second()),
            };
            for (workout, name, sets) in exercises {
                let missing = || Error::Missing((*name).to_owned());
                let (session_exercise, ids) = match workout {
                    None => {
                        let found = found.exercises.get(*name).ok_or_else(missing)?;
                        let exercise = ExerciseId::new(*found);
                        let added = db::session_exercises::add(tx, user, id, exercise).await?;
                        let added = added.ok_or_else(missing)?;
                        (added.session_exercise, vec![added.set])
                    }
                    Some(workout) => {
                        let key = ((*workout).to_owned(), (*name).to_owned());
                        let planned = *found.planned.get(&key).ok_or_else(missing)?;
                        let added =
                            db::session_exercises::add_planned(tx, user, id, planned).await?;
                        let added = added.ok_or_else(missing)?;
                        (added.session_exercise, added.sets)
                    }
                };
                filled.push((session_exercise, ids, sets));
            }
            id
        }
        SessionContents::Begun { workout, sets } => {
            let missing = || Error::Missing((*workout).to_owned());
            let workout = WorkoutId::new(*found.workouts.get(*workout).ok_or_else(missing)?);
            let (id, exercises) = match db::sessions::begin(tx, user, workout, now).await? {
                db::sessions::Begun::Created { session, exercises } => (session, exercises),
                db::sessions::Begun::AlreadyUnfinished(_) => return Err(second()),
                db::sessions::Begun::NotFound => return Err(missing()),
            };
            for (added, sets) in exercises.into_iter().zip(sets) {
                filled.push((added.session_exercise, added.sets, sets));
            }
            id
        }
    };
    for (session_exercise, mut ids, sets) in filled {
        while ids.len() < sets.len() {
            let added = db::sets::add(tx, user, session_exercise).await?;
            ids.push(added.ok_or_else(|| Error::Missing(plan.label.clone()))?);
        }
        for (set, logged) in ids.into_iter().zip(sets) {
            if let Some((done, minutes)) = logged {
                db::sets::save(tx, user, set, done.clone(), minutes_ago(*minutes)).await?;
            }
        }
    }
    match plan.state {
        SessionState::NotStarted => {}
        SessionState::InProgress { started } => {
            db::sessions::start(tx, user, id, minutes_ago(started)).await?;
        }
        SessionState::Finished { started, ended } => {
            db::sessions::start(tx, user, id, minutes_ago(started)).await?;
            db::sessions::finish(tx, user, id, minutes_ago(ended)).await?;
        }
    }
    Ok(id)
}

fn random_code() -> Result<InviteCode, Error> {
    let mut bytes = [0; 5];
    getrandom::fill(&mut bytes).map_err(Error::Random)?;
    Ok(InviteCode::from_bytes(bytes))
}
