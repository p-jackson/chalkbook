use std::{num::NonZeroU8, time::Duration};

use crate::{
    clock, e1rm,
    model::{
        ExerciseId, Instant, Kg, LocalDateTime, Rpe, SessionExerciseId, SessionId, SetId, SetType,
    },
    planned_set::{self, Targets},
};

/// What a Session that follows no Workout is called.
pub const AD_HOC_NAME: &str = "Ad hoc Session";

/// The most reps a Set records, and the most in one run of Partial Reps or
/// one Mini-set.
pub const MAX_REPS: u16 = 999;

/// The most Mini-sets one Myo-rep Set records.
pub const MAX_MINI_SETS: usize = 12;

/// How long after its last Set an unfinished Session counts as
/// [left open](left_open).
pub const LEFT_OPEN_AFTER: Duration = Duration::from_hours(3);

/// How long a deleted Session can still be restored before it's gone for good.
pub const PURGE_AFTER: Duration = Duration::from_hours(30 * 24);

/// The furthest a browser's clock is from UTC, in minutes either side.
pub const MAX_UTC_OFFSET_MINUTES: i64 = 14 * 60;

/// Where a Session is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Created, possibly before reaching the gym, but Start not pressed.
    NotStarted,
    InProgress {
        started: LocalDateTime,
    },
    Finished {
        started: LocalDateTime,
        ended: LocalDateTime,
    },
}

/// One of a user's Sessions, without its exercises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    /// The Workout it follows, or [`AD_HOC_NAME`].
    pub name: String,
    pub status: Status,
}

/// A Session with how many of its Sets are filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub session: Session,
    pub filled_in: u32,
    pub sets: u32,
    /// When its most recent Set was filled in.
    pub last_logged: Option<LocalDateTime>,
}

/// A Session with everything done in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    pub session: Session,
    /// In the Session's order.
    pub exercises: Vec<SessionExercise>,
}

/// One exercise within a Session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionExercise {
    pub id: SessionExerciseId,
    pub exercise: ExerciseId,
    /// The Exercise's name.
    pub name: String,
    /// The Exercise's Load Step.
    pub load_step: Option<Kg>,
    /// In order.
    pub sets: Vec<Set>,
}

/// One Set of a Session Exercise: what was done alongside the targets it was
/// copied with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub id: SetId,
    /// Its Set Type, and the targets copied when it was made. A Set of an ad
    /// hoc exercise has none: [`Targets::EMPTY`].
    pub targets: Targets,
    /// Whether it's an Extra Set, decided when it was made.
    pub is_extra: bool,
    pub done: Done,
    /// When it was first filled in. `None` while it's empty.
    pub logged: Option<LocalDateTime>,
}

/// What was done in a Set. Empty until it has reps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub load: Option<Kg>,
    /// Full reps, or a Myo-rep Set's Activation. 0 is a missed attempt and
    /// still counts as filled in.
    pub reps: Option<u16>,
    /// A To Failure Set never has one: it's always at RPE 10.
    pub rpe: Option<Rpe>,
    /// Only a To Failure Set has them.
    pub partial_reps: Option<u16>,
    /// Each Mini-set's reps, in order. Only a Myo-rep Set has them.
    pub mini_sets: Vec<u16>,
}

impl Done {
    /// Nothing entered yet.
    pub const EMPTY: Self = Self {
        load: None,
        reps: None,
        rpe: None,
        partial_reps: None,
        mini_sets: Vec::new(),
    };
}

/// Why what was sent can't be [`Done`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoneError {
    /// The Load isn't above zero.
    Load,
    /// More than [`MAX_REPS`].
    Reps,
    /// Not from 6 to 10 in half steps.
    Rpe,
    /// More than [`MAX_REPS`].
    PartialReps,
    /// More than [`MAX_MINI_SETS`], or one has more than [`MAX_REPS`].
    MiniSets,
}

/// What a browser sent for a Set: a Load in grams and an RPE in tenths, and
/// counts of reps, each of which may be missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub load_grams: Option<i64>,
    pub reps: Option<u16>,
    pub rpe_tenths: Option<u8>,
    pub partial_reps: Option<u16>,
    pub mini_sets: Vec<u16>,
}

/// Checks what a browser sent for a Set.
pub fn done(sent: Sent) -> Result<Done, DoneError> {
    let too_many = |reps: Option<u16>| reps.is_some_and(|reps| reps > MAX_REPS);
    let load = match sent.load_grams {
        None => None,
        Some(grams) => Some(Kg::from_grams(grams).ok_or(DoneError::Load)?),
    };
    if too_many(sent.reps) {
        return Err(DoneError::Reps);
    }
    let rpe = match sent.rpe_tenths {
        None => None,
        Some(tenths) => Some(Rpe::from_tenths(tenths).ok_or(DoneError::Rpe)?),
    };
    if too_many(sent.partial_reps) {
        return Err(DoneError::PartialReps);
    }
    if sent.mini_sets.len() > MAX_MINI_SETS || sent.mini_sets.iter().any(|reps| *reps > MAX_REPS) {
        return Err(DoneError::MiniSets);
    }
    Ok(Done {
        load,
        reps: sent.reps,
        rpe,
        partial_reps: sent.partial_reps,
        mini_sets: sent.mini_sets,
    })
}

/// What's kept of `done` in a Set of `set_type`: a To Failure Set drops its
/// RPE and Mini-sets, a Myo-rep Set its Partial Reps, and the others both.
pub fn done_as(done: Done, set_type: SetType) -> Done {
    let Done {
        load,
        reps,
        rpe,
        partial_reps,
        mini_sets,
    } = done;
    match set_type {
        SetType::Straight | SetType::Backoff => Done {
            load,
            reps,
            rpe,
            ..Done::EMPTY
        },
        SetType::MyoRep => Done {
            load,
            reps,
            rpe,
            mini_sets,
            ..Done::EMPTY
        },
        SetType::ToFailure => Done {
            load,
            reps,
            partial_reps,
            ..Done::EMPTY
        },
    }
}

/// `set` changed to `set_type`. It keeps its Load, reps, RPE and the targets
/// both types have, and drops the rest.
pub fn with_type(set: Set, set_type: SetType) -> Set {
    Set {
        targets: planned_set::with_type(set.targets, set_type),
        done: done_as(set.done, set_type),
        ..set
    }
}

/// A Set's e1RM, from its full reps: a Myo-rep Set's Activation, and a To
/// Failure Set at RPE 10 (ADR 0002).
pub fn e1rm(set: &Set) -> Option<Kg> {
    let rpe = match set.targets.set_type() {
        SetType::ToFailure => Rpe::from_tenths(100),
        SetType::Straight | SetType::Backoff | SetType::MyoRep => set.done.rpe,
    };
    e1rm::estimate(set.done.load, set.done.reps, rpe)
}

/// What a Backoff Set's Load is planned to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub load: Kg,
    pub percent: NonZeroU8,
    /// The reference Set's e1RM.
    pub of: Kg,
}

/// The suggested Load for the Set at `index` of `exercise`: its planned
/// percent of the e1RM of its reference, the nearest earlier Set that isn't a
/// Backoff. `None` unless it's a Backoff with a percent and a reference that
/// has an e1RM.
pub fn backoff_suggestion(exercise: &SessionExercise, index: usize) -> Option<Suggestion> {
    let Targets::Backoff {
        percent: Some(percent),
        ..
    } = exercise.sets.get(index)?.targets
    else {
        return None;
    };
    let targets: Vec<Targets> = exercise.sets.iter().map(|set| set.targets).collect();
    let reference = exercise
        .sets
        .get(planned_set::backoff_reference(&targets, index)?)?;
    let of = e1rm(reference)?;
    Some(Suggestion {
        load: e1rm::backoff_load(of, percent, exercise.load_step),
        percent,
        of,
    })
}

/// What a Set records beyond its full reps, as its box shows it: a Myo-rep
/// Set's Mini-sets as `+4,4,3`, or a To Failure Set's Partial Reps as `+3p`.
pub fn beyond_full_reps(done: &Done) -> Option<String> {
    if let Some(partial_reps) = done.partial_reps {
        return Some(format!("+{partial_reps}p"));
    }
    if done.mini_sets.is_empty() {
        return None;
    }
    let listed: Vec<String> = done.mini_sets.iter().map(u16::to_string).collect();
    Some(format!("+{}", listed.join(",")))
}

/// Whether a Set is filled in: it has reps, even 0. A Set with only a Load is
/// still empty and is dropped on Finish.
pub fn is_filled_in(done: &Done) -> bool {
    done.reps.is_some()
}

/// The person's wall-clock time at `now`, from their browser's offset from UTC
/// in minutes as the `utc_offset` cookie holds it. A missing or impossible
/// offset counts as UTC (ADR 0008).
pub fn local_now(now: Instant, utc_offset: Option<&str>) -> LocalDateTime {
    let minutes = utc_offset
        .and_then(|offset| offset.trim().parse::<i64>().ok())
        .filter(|minutes| minutes.abs() <= MAX_UTC_OFFSET_MINUTES)
        .unwrap_or(0);
    LocalDateTime::from_millis(now.unix_millis().saturating_add(minutes * 60_000))
}

/// When to finish an unfinished Session that looks left open: the time its last
/// Set was filled in, once [`LEFT_OPEN_AFTER`] has passed since then. `None`
/// while it's still going, or when nothing was filled in.
pub fn left_open(summary: &Summary, now: LocalDateTime) -> Option<LocalDateTime> {
    if matches!(summary.session.status, Status::Finished { .. }) {
        return None;
    }
    let last = summary.last_logged?;
    let after = i64::try_from(LEFT_OPEN_AFTER.as_millis()).unwrap_or(i64::MAX);
    (now.millis().saturating_sub(last.millis()) >= after).then_some(last)
}

/// The Set whose box comes after `set`'s: the next in its Session Exercise, or
/// failing that the first of a later one.
pub fn next_set(log: &Log, set: SetId) -> Option<SetId> {
    let mut sets = log
        .exercises
        .iter()
        .flat_map(|exercise| exercise.sets.iter().map(|set| set.id));
    sets.find(|id| *id == set)?;
    sets.next()
}

/// One empty Set a Planned Exercise starts with in a Session begun from its
/// Workout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedBox {
    pub targets: Targets,
    pub is_extra: bool,
}

/// The Sets a Planned Exercise with `planned` starts with in a new Session, one
/// box each: a box per Planned Set, then Extra Sets until there are as many as
/// the `done_last_time` Sets filled in Last Time through that Planned Exercise.
/// An Extra Set has the targets of the last Planned Set, or none without one.
/// Fewer done Last Time never drops a planned box.
pub fn planned_boxes(planned: &[Targets], done_last_time: usize) -> Vec<PlannedBox> {
    let extra = planned.last().copied().unwrap_or(Targets::EMPTY);
    let planned_boxes = planned.iter().map(|targets| PlannedBox {
        targets: *targets,
        is_extra: false,
    });
    let extra_boxes = std::iter::repeat_n(
        PlannedBox {
            targets: extra,
            is_extra: true,
        },
        done_last_time.saturating_sub(planned.len()),
    );
    planned_boxes.chain(extra_boxes).collect()
}

/// Sessions deleted before this, [`PURGE_AFTER`] ago at `now`, are purged.
pub fn purge_cutoff(now: Instant) -> Instant {
    clock::before(now, PURGE_AFTER)
}

const MINUTE_MILLIS: i64 = 60_000;
const DAY_MILLIS: i64 = 24 * 60 * MINUTE_MILLIS;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A wall-clock time as `18:42`.
pub fn time_of_day(at: LocalDateTime) -> String {
    let minutes = at.millis().rem_euclid(DAY_MILLIS) / MINUTE_MILLIS;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// A wall-clock date as `Mon 5 Jan`.
pub fn day(at: LocalDateTime) -> String {
    let days = at.millis().div_euclid(DAY_MILLIS);
    let weekday = WEEKDAYS
        .get(usize::try_from((days + 3).rem_euclid(7)).unwrap_or(0))
        .copied()
        .unwrap_or_default();
    let (_, month, day_of_month) = civil(days);
    let month = MONTHS.get(month).copied().unwrap_or_default();
    format!("{weekday} {day_of_month} {month}")
}

/// A wall-clock date as `12 Nov`, or `12 Nov 2025` when it isn't in the same
/// year as `now`.
pub fn short_date(at: LocalDateTime, now: LocalDateTime) -> String {
    let (year, month, day_of_month) = civil(at.millis().div_euclid(DAY_MILLIS));
    let (this_year, _, _) = civil(now.millis().div_euclid(DAY_MILLIS));
    let month = MONTHS.get(month).copied().unwrap_or_default();
    if year == this_year {
        format!("{day_of_month} {month}")
    } else {
        format!("{day_of_month} {month} {year}")
    }
}

/// The month a wall-clock time is in, as `January 2026`.
pub fn month(at: LocalDateTime) -> String {
    let (year, month, _) = civil(at.millis().div_euclid(DAY_MILLIS));
    let month = MONTH_NAMES.get(month).copied().unwrap_or_default();
    format!("{month} {year}")
}

/// A wall-clock time as a `datetime-local` input's value: `2026-01-05T18:42`.
pub fn datetime_input(at: LocalDateTime) -> String {
    let (year, month, day_of_month) = civil(at.millis().div_euclid(DAY_MILLIS));
    let minutes = at.millis().rem_euclid(DAY_MILLIS) / MINUTE_MILLIS;
    format!(
        "{year:04}-{:02}-{day_of_month:02}T{:02}:{:02}",
        month + 1,
        minutes / 60,
        minutes % 60,
    )
}

/// Reads a `datetime-local` input's value, `2026-01-05T18:42`, with or without
/// seconds. `None` unless it's a real date and time from year 1 to 9999.
pub fn parse_datetime_input(text: &str) -> Option<LocalDateTime> {
    let (date, time) = text.trim().split_once('T')?;
    let mut date = date.split('-');
    let year = number(date.next()?, 4)?;
    let month = number(date.next()?, 2)?;
    let day_of_month = number(date.next()?, 2)?;
    let mut time = time.split(':');
    let hour = number(time.next()?, 2)?;
    let minute = number(time.next()?, 2)?;
    let second = time.next().map_or(Some(0), |second| number(second, 2))?;
    let valid = date.next().is_none()
        && time.next().is_none()
        && year >= 1
        && (1..=12).contains(&month)
        && day_of_month >= 1
        && day_of_month <= days_in_month(year, month)
        && hour < 24
        && minute < 60
        && second < 60;
    if !valid {
        return None;
    }
    let days = days_from_civil(year, month, day_of_month);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;
    Some(LocalDateTime::from_millis(seconds * 1_000))
}

fn number(text: &str, digits: usize) -> Option<i64> {
    (text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: i64, day_of_month: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let march_based_month = (month + 9) % 12;
    let day_of_year = (153 * march_based_month + 2) / 5 + day_of_month - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// How long from `from` to `to`, as `1:05`. Never negative.
pub fn elapsed(from: LocalDateTime, to: LocalDateTime) -> String {
    let minutes = to.millis().saturating_sub(from.millis()).max(0) / MINUTE_MILLIS;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn civil(days_since_epoch: i64) -> (i64, usize, i64) {
    let shifted = days_since_epoch + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_based_month = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * march_based_month + 2) / 5 + 1;
    let month = if march_based_month < 10 {
        march_based_month + 2
    } else {
        march_based_month - 10
    };
    let year = year_of_era + era * 400 + i64::from(month < 2);
    (year, usize::try_from(month).unwrap_or(0), day_of_month)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ExerciseId;

    const MONDAY_9AM: i64 = 1_767_603_600_000;
    const HOUR: i64 = 60 * MINUTE_MILLIS;

    fn at(millis: i64) -> LocalDateTime {
        LocalDateTime::from_millis(millis)
    }

    fn summary(status: Status, last_logged: Option<i64>) -> Summary {
        Summary {
            session: Session {
                id: SessionId::new(1),
                name: AD_HOC_NAME.to_owned(),
                status,
            },
            filled_in: 1,
            sets: 1,
            last_logged: last_logged.map(at),
        }
    }

    fn exercise(id: i64, sets: &[i64]) -> SessionExercise {
        SessionExercise {
            id: SessionExerciseId::new(id),
            exercise: ExerciseId::new(id),
            name: format!("Exercise {id}"),
            load_step: None,
            sets: sets
                .iter()
                .map(|set| Set {
                    id: SetId::new(*set),
                    targets: Targets::EMPTY,
                    is_extra: false,
                    done: Done::EMPTY,
                    logged: None,
                })
                .collect(),
        }
    }

    fn sent(load_grams: Option<i64>, reps: Option<u16>, rpe_tenths: Option<u8>) -> Sent {
        Sent {
            load_grams,
            reps,
            rpe_tenths,
            ..Sent::default()
        }
    }

    fn set_of(targets: Targets, done: Done) -> Set {
        Set {
            id: SetId::new(1),
            targets,
            is_extra: false,
            done,
            logged: None,
        }
    }

    fn lifted(load_grams: i64, reps: u16, rpe_tenths: u8) -> Done {
        Done {
            load: Kg::from_grams(load_grams),
            reps: Some(reps),
            rpe: Rpe::from_tenths(rpe_tenths),
            ..Done::EMPTY
        }
    }

    fn backoff(percent: u8) -> Targets {
        Targets::Backoff {
            reps: planned_set::RepRange::ANY,
            rpe: None,
            percent: NonZeroU8::new(percent),
        }
    }

    #[test]
    fn what_was_done_is_checked() {
        let rpe = Rpe::from_tenths(85);
        assert_eq!(
            done(sent(Some(102_500), Some(5), Some(85))),
            Ok(Done {
                load: Kg::from_grams(102_500),
                reps: Some(5),
                rpe,
                ..Done::EMPTY
            })
        );
        assert_eq!(
            done(sent(None, Some(0), None)),
            Ok(Done {
                reps: Some(0),
                ..Done::EMPTY
            })
        );
        assert_eq!(done(Sent::default()), Ok(Done::EMPTY));
        let extras = Sent {
            partial_reps: Some(3),
            mini_sets: vec![4, 4, 3],
            ..sent(None, Some(12), None)
        };
        assert_eq!(
            done(extras),
            Ok(Done {
                reps: Some(12),
                partial_reps: Some(3),
                mini_sets: vec![4, 4, 3],
                ..Done::EMPTY
            })
        );
        for (sent, error) in [
            (sent(Some(0), None, None), DoneError::Load),
            (sent(Some(-2_500), None, None), DoneError::Load),
            (sent(None, Some(1_000), None), DoneError::Reps),
            (sent(None, None, Some(55)), DoneError::Rpe),
            (sent(None, None, Some(87)), DoneError::Rpe),
            (sent(None, None, Some(105)), DoneError::Rpe),
            (
                Sent {
                    partial_reps: Some(1_000),
                    ..Sent::default()
                },
                DoneError::PartialReps,
            ),
            (
                Sent {
                    mini_sets: vec![4, 1_000],
                    ..Sent::default()
                },
                DoneError::MiniSets,
            ),
            (
                Sent {
                    mini_sets: vec![3; MAX_MINI_SETS + 1],
                    ..Sent::default()
                },
                DoneError::MiniSets,
            ),
        ] {
            assert_eq!(done(sent.clone()), Err(error), "{sent:?}");
        }
    }

    #[test]
    fn changing_type_keeps_load_reps_rpe_and_drops_what_the_type_lacks() {
        let myo_rep = Done {
            mini_sets: vec![4, 4, 3],
            ..lifted(60_000, 12, 90)
        };
        let to_failure = Done {
            partial_reps: Some(3),
            ..lifted(40_000, 12, 0)
        };
        for (before, from, set_type, after) in [
            (
                myo_rep.clone(),
                SetType::MyoRep,
                SetType::Straight,
                lifted(60_000, 12, 90),
            ),
            (
                myo_rep.clone(),
                SetType::MyoRep,
                SetType::ToFailure,
                lifted(60_000, 12, 0),
            ),
            (
                to_failure.clone(),
                SetType::ToFailure,
                SetType::MyoRep,
                lifted(40_000, 12, 0),
            ),
            (
                to_failure.clone(),
                SetType::ToFailure,
                SetType::ToFailure,
                to_failure.clone(),
            ),
            (
                lifted(100_000, 5, 80),
                SetType::Straight,
                SetType::Backoff,
                lifted(100_000, 5, 80),
            ),
        ] {
            let set = set_of(planned_set::with_type(Targets::EMPTY, from), before);
            let changed = with_type(set.clone(), set_type);
            assert_eq!(changed.done, after, "{from:?} to {set_type:?}");
            assert_eq!(changed.targets.set_type(), set_type);
            assert_eq!((changed.id, changed.logged), (set.id, set.logged));
        }
    }

    #[test]
    fn e1rm_comes_from_full_reps_and_to_failure_is_at_rpe_10() {
        let kg = |grams| Kg::from_grams(grams);
        let straight = set_of(Targets::EMPTY, lifted(100_000, 5, 80));
        let myo_rep = set_of(
            planned_set::with_type(Targets::EMPTY, SetType::MyoRep),
            Done {
                mini_sets: vec![4, 4],
                ..lifted(100_000, 5, 80)
            },
        );
        let to_failure = set_of(
            planned_set::with_type(Targets::EMPTY, SetType::ToFailure),
            Done {
                partial_reps: Some(3),
                ..lifted(85_000, 5, 0)
            },
        );
        let no_rpe = set_of(Targets::EMPTY, lifted(100_000, 5, 0));
        assert_eq!(e1rm(&straight), kg(123_457));
        assert_eq!(e1rm(&myo_rep), kg(123_457));
        assert_eq!(e1rm(&to_failure), kg(100_000));
        assert_eq!(e1rm(&no_rpe), None);
    }

    #[test]
    fn a_backoff_is_suggested_its_percent_of_its_references_e1rm() {
        let mut squat = exercise(1, &[1, 2, 3, 4, 5]);
        squat.load_step = Kg::from_grams(2_500);
        squat.sets[0].targets = backoff(75);
        squat.sets[1].done = lifted(150_000, 3, 90);
        squat.sets[2].targets = backoff(75);
        squat.sets[3].targets = backoff(0);
        squat.sets[4].targets = backoff(80);
        let suggestion = backoff_suggestion(&squat, 2).unwrap();
        assert_eq!(suggestion.of, Kg::from_grams(172_414).unwrap());
        assert_eq!(suggestion.load, Kg::from_grams(130_000).unwrap());
        assert_eq!(suggestion.percent.get(), 75);
        assert_eq!(
            backoff_suggestion(&squat, 4).map(|found| found.load),
            Kg::from_grams(137_500)
        );
        for (index, why) in [
            (0, "no reference"),
            (1, "not a Backoff"),
            (3, "no percent"),
            (5, "no such Set"),
        ] {
            assert_eq!(backoff_suggestion(&squat, index), None, "{why}");
        }
        squat.sets[1].done = lifted(150_000, 10, 90);
        assert_eq!(backoff_suggestion(&squat, 2), None, "no reference e1RM");
    }

    #[test]
    fn mini_sets_and_partial_reps_read_after_the_full_reps() {
        let myo_rep = Done {
            mini_sets: vec![4, 4, 3],
            ..Done::EMPTY
        };
        let to_failure = Done {
            partial_reps: Some(3),
            ..Done::EMPTY
        };
        assert_eq!(beyond_full_reps(&myo_rep).as_deref(), Some("+4,4,3"));
        assert_eq!(beyond_full_reps(&to_failure).as_deref(), Some("+3p"));
        assert_eq!(beyond_full_reps(&Done::EMPTY), None);
    }

    #[test]
    fn a_set_is_filled_in_once_it_has_reps_even_zero() {
        let only_load = Done {
            load: Kg::from_grams(100_000),
            ..Done::EMPTY
        };
        assert!(!is_filled_in(&only_load));
        assert!(!is_filled_in(&Done::EMPTY));
        for reps in [0, 5] {
            assert!(is_filled_in(&Done {
                reps: Some(reps),
                ..Done::EMPTY
            }));
        }
    }

    #[test]
    fn local_now_adds_the_browsers_offset_or_nothing() {
        let now = Instant::from_unix_millis(MONDAY_9AM);
        for (cookie, hours) in [
            (Some("780"), 13),
            (Some("-300"), -5),
            (Some(" 60 "), 1),
            (Some("840"), 14),
            (Some("841"), 0),
            (Some("-841"), 0),
            (Some("1h"), 0),
            (Some(""), 0),
            (None, 0),
        ] {
            assert_eq!(
                local_now(now, cookie),
                at(MONDAY_9AM + hours * HOUR),
                "{cookie:?}"
            );
        }
    }

    #[test]
    fn a_session_is_left_open_three_hours_after_its_last_set() {
        let last = MONDAY_9AM;
        let in_progress = Status::InProgress { started: at(last) };
        let open = summary(in_progress, Some(last));
        assert_eq!(left_open(&open, at(last + 3 * HOUR - 1)), None);
        assert_eq!(left_open(&open, at(last + 3 * HOUR)), Some(at(last)));
        assert_eq!(
            left_open(
                &summary(Status::NotStarted, Some(last)),
                at(last + 4 * HOUR)
            ),
            Some(at(last))
        );
        assert_eq!(
            left_open(&summary(in_progress, None), at(last + 4 * HOUR)),
            None
        );
        let finished = Status::Finished {
            started: at(last),
            ended: at(last),
        };
        assert_eq!(
            left_open(&summary(finished, Some(last)), at(last + 4 * HOUR)),
            None
        );
    }

    #[test]
    fn the_next_box_is_the_next_set_then_the_next_exercises_first() {
        let log = Log {
            session: summary(Status::NotStarted, None).session,
            exercises: vec![exercise(1, &[10, 11]), exercise(2, &[]), exercise(3, &[30])],
        };
        for (set, next) in [(10, Some(11)), (11, Some(30)), (30, None), (99, None)] {
            assert_eq!(
                next_set(&log, SetId::new(set)),
                next.map(SetId::new),
                "{set}"
            );
        }
    }

    #[test]
    fn wall_clock_times_read_as_they_were_seen() {
        assert_eq!(time_of_day(at(MONDAY_9AM)), "9:00");
        assert_eq!(
            time_of_day(at(MONDAY_9AM + 9 * HOUR + 42 * MINUTE_MILLIS)),
            "18:42"
        );
        assert_eq!(time_of_day(at(MONDAY_9AM - 9 * HOUR)), "0:00");
        assert_eq!(day(at(MONDAY_9AM)), "Mon 5 Jan");
        assert_eq!(day(at(MONDAY_9AM - 9 * HOUR - 1)), "Sun 4 Jan");
        assert_eq!(day(at(0)), "Thu 1 Jan");
        assert_eq!(day(at(951_782_400_000)), "Tue 29 Feb");
        assert_eq!(day(at(1_798_675_200_000)), "Thu 31 Dec");
        assert_eq!(day(at(-DAY_MILLIS)), "Wed 31 Dec");
    }

    #[test]
    fn short_dates_have_a_year_only_outside_nows() {
        let now = at(MONDAY_9AM);
        assert_eq!(short_date(at(MONDAY_9AM - 9 * HOUR), now), "5 Jan");
        assert_eq!(short_date(at(MONDAY_9AM - 9 * HOUR - 1), now), "4 Jan");
        assert_eq!(short_date(at(1_767_225_600_000 - 1), now), "31 Dec 2025");
        assert_eq!(short_date(at(1_798_675_200_000), now), "31 Dec");
        assert_eq!(short_date(at(951_782_400_000), now), "29 Feb 2000");
    }

    #[test]
    fn months_read_in_full_with_their_year() {
        assert_eq!(month(at(MONDAY_9AM)), "January 2026");
        assert_eq!(month(at(MONDAY_9AM - 9 * HOUR - 1)), "January 2026");
        assert_eq!(month(at(1_767_225_600_000 - 1)), "December 2025");
        assert_eq!(month(at(951_782_400_000)), "February 2000");
        assert_eq!(month(at(0)), "January 1970");
        assert_eq!(month(at(-1)), "December 1969");
    }

    #[test]
    fn datetime_inputs_round_trip() {
        for millis in [
            MONDAY_9AM,
            MONDAY_9AM + 9 * HOUR + 42 * MINUTE_MILLIS,
            951_782_400_000,
            1_798_675_200_000 + 23 * HOUR + 59 * MINUTE_MILLIS,
            0,
            -DAY_MILLIS,
        ] {
            let shown = datetime_input(at(millis));
            assert_eq!(parse_datetime_input(&shown), Some(at(millis)), "{shown}");
        }
        assert_eq!(datetime_input(at(MONDAY_9AM)), "2026-01-05T09:00");
        assert_eq!(datetime_input(at(951_782_400_000)), "2000-02-29T00:00");
    }

    #[test]
    fn datetime_inputs_may_have_seconds_and_must_be_real() {
        assert_eq!(
            parse_datetime_input(" 2026-01-05T09:00:30 "),
            Some(at(MONDAY_9AM + 30_000))
        );
        for text in [
            "",
            "2026-01-05",
            "2026-01-05 09:00",
            "2026-1-05T09:00",
            "2026-01-05T9:00",
            "2026-13-05T09:00",
            "2026-00-05T09:00",
            "2026-02-29T09:00",
            "2026-04-31T09:00",
            "2026-01-05T24:00",
            "2026-01-05T09:60",
            "2026-01-05T09:00:60",
            "2026-01-05T09:00:00:00",
            "0000-01-01T00:00",
            "+2026-01-05T09:00",
            "2026-01-05T09:0a",
        ] {
            assert_eq!(parse_datetime_input(text), None, "{text:?}");
        }
        assert!(parse_datetime_input("2024-02-29T09:00").is_some());
    }

    #[test]
    fn sessions_are_purged_thirty_days_after_deletion() {
        let now = Instant::from_unix_millis(MONDAY_9AM);
        assert_eq!(
            purge_cutoff(now),
            Instant::from_unix_millis(MONDAY_9AM - 30 * DAY_MILLIS)
        );
    }

    #[test]
    fn elapsed_time_is_hours_and_minutes() {
        let start = at(MONDAY_9AM);
        for (minutes, shown) in [
            (0, "0:00"),
            (5, "0:05"),
            (65, "1:05"),
            (600, "10:00"),
            (-5, "0:00"),
        ] {
            assert_eq!(
                elapsed(start, at(MONDAY_9AM + minutes * MINUTE_MILLIS)),
                shown
            );
        }
    }

    fn straight(reps: u8) -> Targets {
        let reps = NonZeroU8::new(reps);
        Targets::Straight {
            reps: planned_set::RepRange::new(reps, reps).unwrap_or(planned_set::RepRange::ANY),
            rpe: None,
        }
    }

    fn boxes(planned: &[Targets], done_last_time: usize) -> Vec<(Targets, bool)> {
        planned_boxes(planned, done_last_time)
            .into_iter()
            .map(|planned| (planned.targets, planned.is_extra))
            .collect()
    }

    #[test]
    fn fewer_sets_last_time_keeps_every_planned_box() {
        let plan = [straight(5), straight(5), straight(3)];
        let planned = vec![
            (straight(5), false),
            (straight(5), false),
            (straight(3), false),
        ];
        assert_eq!(boxes(&plan, 1), planned);
        assert_eq!(boxes(&plan, 0), planned);
        assert_eq!(boxes(&plan, 3), planned);
    }

    #[test]
    fn more_sets_last_time_adds_extra_sets_with_the_last_planned_targets() {
        let plan = [straight(5), straight(3)];
        assert_eq!(
            boxes(&plan, 4),
            [
                (straight(5), false),
                (straight(3), false),
                (straight(3), true),
                (straight(3), true),
            ]
        );
    }

    #[test]
    fn a_plan_edited_down_after_doing_more_shows_the_difference_as_extra_sets() {
        let edited_from_four_to_three = [straight(8); 3];
        assert_eq!(
            boxes(&edited_from_four_to_three, 4),
            [
                (straight(8), false),
                (straight(8), false),
                (straight(8), false),
                (straight(8), true),
            ]
        );
    }

    #[test]
    fn extra_sets_of_a_plan_with_no_sets_have_no_targets() {
        assert_eq!(boxes(&[], 0), []);
        assert_eq!(
            boxes(&[], 2),
            [(Targets::EMPTY, true), (Targets::EMPTY, true)]
        );
    }
}
