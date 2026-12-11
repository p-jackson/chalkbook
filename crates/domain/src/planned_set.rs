use std::num::NonZeroU8;

use crate::model::{Rpe, SetType};

/// What a Planned Set prescribes, by Set Type. Every target is optional, and
/// there is never a Load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Targets {
    Straight {
        reps: RepRange,
        rpe: Option<Rpe>,
    },
    Backoff {
        reps: RepRange,
        rpe: Option<Rpe>,
        /// The Load, as a percentage of the [reference](backoff_reference)
        /// set's e1RM.
        percent: Option<NonZeroU8>,
    },
    MyoRep {
        /// The Activation's reps.
        reps: RepRange,
        /// The Activation's RPE.
        rpe: Option<Rpe>,
        /// The reps of each Mini-set.
        mini_reps: Option<NonZeroU8>,
        /// How many Mini-sets.
        mini_count: Option<NonZeroU8>,
    },
    /// Always at RPE 10, so it has no RPE target.
    ToFailure {
        reps: RepRange,
    },
}

impl Targets {
    /// A Straight Set with no targets: what a new Planned Exercise starts with.
    pub const EMPTY: Self = Self::Straight {
        reps: RepRange::ANY,
        rpe: None,
    };

    pub const fn set_type(self) -> SetType {
        match self {
            Self::Straight { .. } => SetType::Straight,
            Self::Backoff { .. } => SetType::Backoff,
            Self::MyoRep { .. } => SetType::MyoRep,
            Self::ToFailure { .. } => SetType::ToFailure,
        }
    }

    pub const fn reps(self) -> RepRange {
        match self {
            Self::Straight { reps, .. }
            | Self::Backoff { reps, .. }
            | Self::MyoRep { reps, .. }
            | Self::ToFailure { reps } => reps,
        }
    }

    pub const fn rpe(self) -> Option<Rpe> {
        match self {
            Self::Straight { rpe, .. } | Self::Backoff { rpe, .. } | Self::MyoRep { rpe, .. } => {
                rpe
            }
            Self::ToFailure { .. } => None,
        }
    }
}

/// A rep target. With only a `from` it means exactly that many reps, and with
/// only a `to` it means up to that many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepRange {
    from: Option<NonZeroU8>,
    to: Option<NonZeroU8>,
}

impl RepRange {
    /// No rep target.
    pub const ANY: Self = Self {
        from: None,
        to: None,
    };

    /// `None` if `from` is more than `to`.
    pub fn new(from: Option<NonZeroU8>, to: Option<NonZeroU8>) -> Option<Self> {
        let backwards = from.zip(to).is_some_and(|(from, to)| from > to);
        (!backwards).then_some(Self { from, to })
    }

    pub const fn from(self) -> Option<NonZeroU8> {
        self.from
    }

    pub const fn to(self) -> Option<NonZeroU8> {
        self.to
    }
}

/// A numeric target that's changed one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    RepsFrom,
    RepsTo,
    BackoffPercent,
    MiniReps,
    MiniCount,
}

impl Field {
    const ALL: [Self; 5] = [
        Self::RepsFrom,
        Self::RepsTo,
        Self::BackoffPercent,
        Self::MiniReps,
        Self::MiniCount,
    ];

    /// The highest value it takes. The lowest is 1.
    pub const fn max(self) -> u8 {
        match self {
            Self::RepsFrom | Self::RepsTo | Self::MiniReps | Self::MiniCount => 99,
            Self::BackoffPercent => 100,
        }
    }

    /// Its stable name, as sent by forms.
    pub const fn key(self) -> &'static str {
        match self {
            Self::RepsFrom => "reps_from",
            Self::RepsTo => "reps_to",
            Self::BackoffPercent => "backoff_percent",
            Self::MiniReps => "mini_reps",
            Self::MiniCount => "mini_count",
        }
    }

    /// The field whose [`key`](Self::key) is `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.key() == key)
    }
}

/// One press of a target's stepper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Down,
    /// From no target, this starts at a usual value.
    Up,
    /// Back to no target.
    Clear,
}

/// The change would make the rep range's `from` more than its `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeBackwards;

/// Changes one target by one step. It stops at 1 and at the field's
/// [`max`](Field::max), and a field the Set Type doesn't have changes nothing.
pub fn step(targets: Targets, field: Field, step: Step) -> Result<Targets, RangeBackwards> {
    let mut changed = targets;
    match (&mut changed, field) {
        (
            Targets::Straight { reps, .. }
            | Targets::Backoff { reps, .. }
            | Targets::MyoRep { reps, .. }
            | Targets::ToFailure { reps },
            Field::RepsFrom | Field::RepsTo,
        ) => *reps = step_reps(*reps, field, step)?,
        (Targets::Backoff { percent, .. }, Field::BackoffPercent) => {
            *percent = stepped(*percent, step, 85, field.max());
        }
        (Targets::MyoRep { mini_reps, .. }, Field::MiniReps) => {
            *mini_reps = stepped(*mini_reps, step, 5, field.max());
        }
        (Targets::MyoRep { mini_count, .. }, Field::MiniCount) => {
            *mini_count = stepped(*mini_count, step, 3, field.max());
        }
        (_, Field::BackoffPercent | Field::MiniReps | Field::MiniCount) => {}
    }
    Ok(changed)
}

const USUAL_REPS: u8 = 5;

fn step_reps(reps: RepRange, field: Field, step: Step) -> Result<RepRange, RangeBackwards> {
    let RepRange { from, to } = reps;
    let (from, to) = if field == Field::RepsFrom {
        let start = to.map_or(USUAL_REPS, |to| to.get().min(USUAL_REPS));
        (stepped(from, step, start, field.max()), to)
    } else {
        let start = from.map_or(USUAL_REPS, NonZeroU8::get);
        (from, stepped(to, step, start, field.max()))
    };
    RepRange::new(from, to).ok_or(RangeBackwards)
}

fn stepped(value: Option<NonZeroU8>, step: Step, start: u8, max: u8) -> Option<NonZeroU8> {
    let next = match (step, value) {
        (Step::Clear, _) | (Step::Down, None) => return None,
        (Step::Up, None) => start,
        (Step::Up, Some(value)) => value.get().saturating_add(1).min(max),
        (Step::Down, Some(value)) => value.get().saturating_sub(1).max(1),
    };
    NonZeroU8::new(next)
}

/// Changes the RPE target. A To Failure Set has none, so it doesn't change.
pub fn with_rpe(targets: Targets, new: Option<Rpe>) -> Targets {
    let mut changed = targets;
    match &mut changed {
        Targets::Straight { rpe, .. }
        | Targets::Backoff { rpe, .. }
        | Targets::MyoRep { rpe, .. } => *rpe = new,
        Targets::ToFailure { .. } => {}
    }
    changed
}

/// Changes the Set Type, keeping the targets both types have and dropping the
/// rest.
pub fn with_type(targets: Targets, set_type: SetType) -> Targets {
    if targets.set_type() == set_type {
        return targets;
    }
    let reps = targets.reps();
    let rpe = targets.rpe();
    match set_type {
        SetType::Straight => Targets::Straight { reps, rpe },
        SetType::Backoff => Targets::Backoff {
            reps,
            rpe,
            percent: None,
        },
        SetType::MyoRep => Targets::MyoRep {
            reps,
            rpe,
            mini_reps: None,
            mini_count: None,
        },
        SetType::ToFailure => Targets::ToFailure { reps },
    }
}

/// The index of the set a Backoff at `index` takes its percentage from: the
/// nearest earlier one that isn't a Backoff.
pub fn backoff_reference(sets: &[Targets], index: usize) -> Option<usize> {
    sets.iter()
        .take(index)
        .rposition(|targets| targets.set_type() != SetType::Backoff)
}

/// One set's targets without its Set Type: `4–6 @8 · 85%`. `None` when a To
/// Failure Set has no rep target, since there's then nothing to say.
pub fn describe(targets: Targets) -> Option<String> {
    let reps = describe_reps(targets.reps());
    if targets.set_type() == SetType::ToFailure {
        return reps;
    }
    let reps = reps.unwrap_or_else(|| "any reps".to_owned());
    let rpe = targets
        .rpe()
        .map_or_else(String::new, |rpe| format!(" @{rpe}"));
    let rest = match targets {
        Targets::Backoff { percent, .. } => {
            percent.map_or_else(String::new, |percent| format!(" · {percent}%"))
        }
        Targets::MyoRep {
            mini_reps,
            mini_count,
            ..
        } => describe_mini_sets(mini_count, mini_reps),
        Targets::Straight { .. } | Targets::ToFailure { .. } => String::new(),
    };
    Some(format!("{reps}{rpe}{rest}"))
}

/// A Planned Exercise's sets, one entry per run of sets that read the same:
/// `1–3 @8` then `3 × Backoff 4–6 @8 · 85%`.
pub fn summarize(sets: impl IntoIterator<Item = Targets>) -> Vec<String> {
    let mut runs: Vec<(usize, String)> = Vec::new();
    for targets in sets {
        let text = describe_with_type(targets);
        match runs.last_mut() {
            Some((count, last)) if *last == text => *count += 1,
            _ => runs.push((1, text)),
        }
    }
    runs.into_iter()
        .map(|(count, text)| match count {
            1 => text,
            count => format!("{count} × {text}"),
        })
        .collect()
}

/// One set's targets after its Set Type, unless it's Straight: `Backoff 4–6
/// @8 · 85%`, or just `To Failure`.
pub fn describe_with_type(targets: Targets) -> String {
    let set_type = targets.set_type();
    match (set_type, describe(targets)) {
        (SetType::Straight, Some(text)) => text,
        (_, Some(text)) => format!("{} {text}", set_type.label()),
        (_, None) => set_type.label().to_owned(),
    }
}

fn describe_mini_sets(count: Option<NonZeroU8>, reps: Option<NonZeroU8>) -> String {
    match (count, reps) {
        (Some(count), Some(reps)) => format!(" + {count} × {reps}"),
        (Some(NonZeroU8::MIN), None) => " + 1 Mini-set".to_owned(),
        (Some(count), None) => format!(" + {count} Mini-sets"),
        (None, Some(reps)) => format!(" + Mini-sets of {reps}"),
        (None, None) => String::new(),
    }
}

fn describe_reps(reps: RepRange) -> Option<String> {
    match (reps.from, reps.to) {
        (None, None) => None,
        (None, Some(to)) => Some(format!("up to {to}")),
        (Some(from), Some(to)) if from != to => Some(format!("{from}–{to}")),
        (Some(from), _) => Some(from.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(value: u8) -> Option<NonZeroU8> {
        NonZeroU8::new(value)
    }

    fn reps(from: u8, to: u8) -> RepRange {
        RepRange::new(n(from), n(to)).unwrap()
    }

    fn straight(from: u8, to: u8, rpe: u8) -> Targets {
        Targets::Straight {
            reps: reps(from, to),
            rpe: Rpe::from_tenths(rpe),
        }
    }

    fn backoff(from: u8, to: u8, rpe: u8, percent: u8) -> Targets {
        Targets::Backoff {
            reps: reps(from, to),
            rpe: Rpe::from_tenths(rpe),
            percent: n(percent),
        }
    }

    fn myo_rep(from: u8, to: u8, rpe: u8, count: u8, mini_reps: u8) -> Targets {
        Targets::MyoRep {
            reps: reps(from, to),
            rpe: Rpe::from_tenths(rpe),
            mini_reps: n(mini_reps),
            mini_count: n(count),
        }
    }

    fn to_failure(from: u8, to: u8) -> Targets {
        Targets::ToFailure {
            reps: reps(from, to),
        }
    }

    #[test]
    fn summaries_show_every_target_and_group_equal_sets() {
        for (sets, summary) in [
            (vec![], ""),
            (vec![Targets::EMPTY], "any reps"),
            (vec![straight(5, 0, 0)], "5"),
            (vec![straight(5, 0, 0), straight(5, 5, 0)], "2 × 5"),
            (vec![straight(0, 8, 85)], "up to 8 @8.5"),
            (vec![straight(0, 0, 80)], "any reps @8"),
            (
                vec![
                    straight(1, 3, 80),
                    backoff(4, 6, 80, 85),
                    backoff(4, 6, 80, 85),
                    backoff(4, 6, 80, 85),
                ],
                "1–3 @8, 3 × Backoff 4–6 @8 · 85%",
            ),
            (vec![backoff(0, 0, 0, 0)], "Backoff any reps"),
            (vec![myo_rep(12, 15, 90, 4, 5)], "Myo-rep 12–15 @9 + 4 × 5"),
            (
                vec![myo_rep(12, 15, 90, 4, 0)],
                "Myo-rep 12–15 @9 + 4 Mini-sets",
            ),
            (vec![myo_rep(12, 15, 0, 1, 0)], "Myo-rep 12–15 + 1 Mini-set"),
            (
                vec![myo_rep(12, 15, 90, 0, 5)],
                "Myo-rep 12–15 @9 + Mini-sets of 5",
            ),
            (vec![myo_rep(0, 0, 0, 0, 0)], "Myo-rep any reps"),
            (
                vec![to_failure(10, 15), to_failure(10, 15), to_failure(0, 0)],
                "2 × To Failure 10–15, To Failure",
            ),
            (
                vec![straight(5, 5, 80), to_failure(0, 0), straight(5, 5, 80)],
                "5 @8, To Failure, 5 @8",
            ),
        ] {
            assert_eq!(summarize(sets.clone()).join(", "), summary, "{sets:?}");
        }
    }

    #[test]
    fn a_rep_range_cant_run_backwards() {
        assert_eq!(RepRange::new(n(6), n(5)), None);
        assert!(RepRange::new(n(5), n(5)).is_some());
        assert!(RepRange::new(n(5), None).is_some());
    }

    #[test]
    fn steps_change_one_target_and_stop_at_its_limits() {
        for (before, field, press, after) in [
            (Targets::EMPTY, Field::RepsFrom, Step::Up, straight(5, 0, 0)),
            (Targets::EMPTY, Field::RepsFrom, Step::Down, Targets::EMPTY),
            (Targets::EMPTY, Field::RepsTo, Step::Up, straight(0, 5, 0)),
            (
                straight(0, 3, 0),
                Field::RepsFrom,
                Step::Up,
                straight(3, 3, 0),
            ),
            (
                straight(8, 0, 0),
                Field::RepsTo,
                Step::Up,
                straight(8, 8, 0),
            ),
            (
                straight(3, 5, 80),
                Field::RepsTo,
                Step::Up,
                straight(3, 6, 80),
            ),
            (
                straight(3, 5, 80),
                Field::RepsFrom,
                Step::Down,
                straight(2, 5, 80),
            ),
            (
                straight(3, 5, 80),
                Field::RepsFrom,
                Step::Clear,
                straight(0, 5, 80),
            ),
            (
                straight(1, 5, 0),
                Field::RepsFrom,
                Step::Down,
                straight(1, 5, 0),
            ),
            (
                straight(1, 99, 0),
                Field::RepsTo,
                Step::Up,
                straight(1, 99, 0),
            ),
            (
                to_failure(0, 0),
                Field::RepsFrom,
                Step::Up,
                to_failure(5, 0),
            ),
            (
                backoff(0, 0, 0, 0),
                Field::BackoffPercent,
                Step::Up,
                backoff(0, 0, 0, 85),
            ),
            (
                backoff(4, 6, 80, 100),
                Field::BackoffPercent,
                Step::Up,
                backoff(4, 6, 80, 100),
            ),
            (
                myo_rep(0, 0, 0, 0, 0),
                Field::MiniReps,
                Step::Up,
                myo_rep(0, 0, 0, 0, 5),
            ),
            (
                myo_rep(0, 0, 0, 0, 5),
                Field::MiniCount,
                Step::Up,
                myo_rep(0, 0, 0, 3, 5),
            ),
            (
                myo_rep(0, 0, 0, 3, 5),
                Field::MiniCount,
                Step::Down,
                myo_rep(0, 0, 0, 2, 5),
            ),
            (
                straight(3, 5, 80),
                Field::MiniReps,
                Step::Up,
                straight(3, 5, 80),
            ),
        ] {
            assert_eq!(
                step(before, field, press),
                Ok(after),
                "{before:?} {field:?} {press:?}"
            );
        }
    }

    #[test]
    fn steps_that_would_turn_the_range_backwards_are_refused() {
        for (field, press) in [(Field::RepsFrom, Step::Up), (Field::RepsTo, Step::Down)] {
            assert_eq!(step(straight(5, 5, 0), field, press), Err(RangeBackwards));
        }
    }

    #[test]
    fn changing_type_keeps_shared_targets_and_drops_the_rest() {
        for (before, set_type, after) in [
            (straight(4, 6, 80), SetType::Backoff, backoff(4, 6, 80, 0)),
            (backoff(4, 6, 80, 85), SetType::Straight, straight(4, 6, 80)),
            (
                backoff(4, 6, 80, 85),
                SetType::Backoff,
                backoff(4, 6, 80, 85),
            ),
            (
                backoff(4, 6, 80, 85),
                SetType::MyoRep,
                myo_rep(4, 6, 80, 0, 0),
            ),
            (
                myo_rep(12, 15, 90, 4, 5),
                SetType::ToFailure,
                to_failure(12, 15),
            ),
            (to_failure(12, 15), SetType::Straight, straight(12, 15, 0)),
        ] {
            assert_eq!(with_type(before, set_type), after, "{before:?}");
        }
    }

    #[test]
    fn the_rpe_target_changes_except_to_failure() {
        let nine = Rpe::from_tenths(90);
        assert_eq!(with_rpe(straight(5, 5, 80), nine), straight(5, 5, 90));
        assert_eq!(with_rpe(straight(5, 5, 80), None), straight(5, 5, 0));
        assert_eq!(with_rpe(to_failure(5, 5), nine), to_failure(5, 5));
    }

    #[test]
    fn a_backoffs_reference_is_the_nearest_earlier_set_that_isnt_one() {
        let sets = [
            backoff(4, 6, 80, 85),
            straight(1, 3, 80),
            to_failure(0, 0),
            backoff(4, 6, 80, 85),
            backoff(4, 6, 80, 85),
        ];
        for (index, reference) in [(0, None), (3, Some(2)), (4, Some(2)), (2, Some(1))] {
            assert_eq!(backoff_reference(&sets, index), reference, "{index}");
        }
    }

    #[test]
    fn fields_read_back_from_their_keys() {
        for field in Field::ALL {
            assert_eq!(Field::from_key(field.key()), Some(field));
        }
        assert_eq!(Field::from_key("rpe"), None);
    }
}
