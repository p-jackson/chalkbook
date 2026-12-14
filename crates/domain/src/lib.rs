/// What a user signs up and logs in with: an email address and a password.
pub mod account;
/// The injected source of the current time. Nothing else may read the wall
/// clock, so tests and fixtures can freeze it.
pub mod clock;
/// e1RM: the estimate of a one-rep max from one set, by the Helms RPE chart
/// (ADR 0002), and the Backoff Load worked out from it.
pub mod e1rm;
/// Exercises: the named movements in each user's own list, and the starter list
/// a new user gets.
pub mod exercise;
/// History shown while a Session Exercise is logged: its Last Time, and the
/// Best of its Exercise. Only finished Sessions feed either, and neither
/// suggests progression.
pub mod history;
/// Invite codes, the only way to sign up. Each is 8 characters of Crockford
/// base32, single-use, and lasts [`invite::INVITE_LIFETIME`]. Only a code's
/// SHA-256 [`invite::CodeHash`] is stored.
pub mod invite;
/// Reading a weight typed in kg. Showing one is [`model::Kg`]'s `Display`.
pub mod kg;
/// Logins: the record of a signed-in browser, never called a session. A Login
/// lives [`login::LOGIN_LIFETIME`] from when it was last extended, and is
/// extended at most once every [`login::EXTEND_EVERY`] while it's used. Both
/// times come from the [`clock::Clock`].
pub mod login;
/// The limit on guessing passwords: how many logins may fail for one email, and
/// from one client, before more are refused for a while.
pub mod login_attempts;
/// Value types shared by every crate, with only constructors, accessors and
/// display formatting. Computations are free functions in sibling modules,
/// never methods on these types, so `ui`, which may import only this module,
/// can't call them.
pub mod model;
/// The rules every name a user gives something follows.
pub mod name;
/// Planned Sets: what each Set Type's targets are, how they change, and how they
/// read in a summary.
pub mod planned_set;
/// Progress: what an Exercise's finished Sessions add up to, for its charts:
/// a Best and a Volume Load per Session. Measured values only, never
/// coaching.
pub mod progress;
/// Sessions: what was done in the gym, the rules of their lifecycle, and how
/// their floating wall-clock times read (ADR 0008).
pub mod session;
/// Workouts: the plans a user follows, made of ordered Planned Exercises.
pub mod workout;
