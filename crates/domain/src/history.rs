use std::num::NonZeroU16;

use crate::{
    e1rm,
    model::{Kg, LocalDateTime, SetId},
    session::{self, Done, SessionExercise, Set},
};

/// Last Time: the most recent finished Session Exercise that followed the same
/// Planned Exercise, or failing that, the most recent finished one of the same
/// Exercise anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastTime {
    /// When its Session started.
    pub started: LocalDateTime,
    /// Its Session's name: its Workout's, or [`session::AD_HOC_NAME`].
    pub source: String,
    /// Its filled-in Sets, in order.
    pub sets: Vec<Set>,
}

/// One value of a [`Best`] and the Set it comes from: the most recent one on a
/// tie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held<T> {
    pub value: T,
    pub set: SetId,
}

/// The heaviest Load done for at least `reps` full reps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heaviest {
    pub load: Held<Kg>,
    pub reps: NonZeroU16,
}

/// Best: what an Exercise's finished Sets did at most, counting only full
/// reps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Best {
    /// Some of its Sets have a Load. At least one half is there.
    Loaded {
        /// `None` without a rep count to reach, or when no Set reached it.
        heaviest: Option<Heaviest>,
        e1rm: Option<Held<Kg>>,
    },
    /// None of its Sets has a Load: the most full reps.
    MostReps(Held<u16>),
}

/// What's shown of a Session Exercise's history while it's logged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub last_time: Option<LastTime>,
    pub best: Option<Best>,
}

/// The History of `exercise`, from its Last Time and the finished Sets of its
/// Exercise, which needn't be all of them: [`best`] says which it needs.
pub fn of(exercise: &SessionExercise, last_time: Option<LastTime>, sets: &[Set]) -> History {
    let best = best(sets, at_least(exercise, last_time.as_ref()));
    History { last_time, best }
}

/// How many full reps [`Best`]'s heaviest Load is for: the first Set's rep
/// target minimum, or failing that the reps of Last Time's first Set. `None`
/// with neither, and a 0-rep Set gives none.
pub fn at_least(exercise: &SessionExercise, last_time: Option<&LastTime>) -> Option<NonZeroU16> {
    let target = exercise.sets.first()?.targets.reps().from();
    target.map(NonZeroU16::from).or_else(|| {
        let first = last_time?.sets.first()?;
        NonZeroU16::new(first.done.reps?)
    })
}

/// Best from `sets`: the heaviest Load done for `at_least` full reps or more,
/// and the highest e1RM, or the most full reps when none has a Load. Mini-sets
/// and Partial Reps never count, a Myo-rep Set's Activation does, and a 0-rep
/// Set counts for nothing. The most recent Set wins a tie. Of the Sets with the
/// same Set Type, reps and RPE, only the heaviest, most recent one matters.
pub fn best(sets: &[Set], at_least: Option<NonZeroU16>) -> Option<Best> {
    let counted: Vec<&Set> = sets
        .iter()
        .filter(|set| set.done.reps.is_some_and(|reps| reps > 0))
        .collect();
    let recency = |set: &Set| (set.logged, set.id);
    if counted.iter().all(|set| set.done.load.is_none()) {
        let most = counted
            .iter()
            .max_by_key(|set| (set.done.reps, recency(set)))?;
        return Some(Best::MostReps(Held {
            value: most.done.reps?,
            set: most.id,
        }));
    }
    let heaviest = at_least.and_then(|reps| {
        let (load, set) = counted
            .iter()
            .filter(|set| set.done.reps >= Some(reps.get()))
            .filter_map(|set| Some((set.done.load?, set)))
            .max_by_key(|(load, set)| (*load, recency(set)))?;
        Some(Heaviest {
            load: Held {
                value: load,
                set: set.id,
            },
            reps,
        })
    });
    let e1rm = counted
        .iter()
        .filter_map(|set| Some((session::e1rm(set)?, set)))
        .max_by_key(|(e1rm, set)| (*e1rm, recency(set)))
        .map(|(value, set)| Held { value, set: set.id });
    (heaviest.is_some() || e1rm.is_some()).then_some(Best::Loaded { heaviest, e1rm })
}

/// The Set of Last Time that Same as last fills the Set at `index` from: the
/// one at the same position.
pub fn same_as_last(last_time: Option<&LastTime>, index: usize) -> Option<&Set> {
    last_time?.sets.get(index)
}

/// What was done in a Set, as Last Time lists it: `100×5 @8`, `60×14 @9
/// +5,4,4`, `40×12 +3p`, or `12 reps` without a Load.
pub fn describe_set(done: &Done) -> String {
    let reps = done.reps.unwrap_or_default();
    let done_text = match done.load {
        Some(load) => format!("{load}×{reps}"),
        None => format!("{reps} reps"),
    };
    let rpe = done.rpe.map(|rpe| format!("@{rpe}"));
    [Some(done_text), rpe, session::beyond_full_reps(done)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

/// When and in which Session Last Time was, as shown before its Sets: `12 Nov
/// · Upper B`, dated as [`session::short_date`] has it from `now`.
pub fn describe_when(last_time: &LastTime, now: LocalDateTime) -> String {
    format!(
        "{} · {}",
        session::short_date(last_time.started, now),
        last_time.source
    )
}

/// Best as shown after its label: `105 × 5+ · ≈e1RM 128`, either half alone,
/// or `15 reps`.
pub fn describe_best(best: &Best) -> String {
    match best {
        Best::Loaded { heaviest, e1rm } => {
            let heaviest = heaviest.map(|found| format!("{} × {}+", found.load.value, found.reps));
            let e1rm = e1rm.map(|found| format!("≈e1RM {}", e1rm::nearest_kg(found.value)));
            [heaviest, e1rm]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
        }
        Best::MostReps(most) => format!("{} reps", most.value),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU8;

    use super::*;
    use crate::{
        model::{ExerciseId, Rpe, SessionExerciseId, SetType},
        planned_set::{self, RepRange, Targets},
    };

    const DAY: i64 = 24 * 60 * 60 * 1000;
    const MONDAY_9AM: i64 = 1_767_603_600_000;

    fn set(id: i64, set_type: SetType, done: Done) -> Set {
        Set {
            id: SetId::new(id),
            targets: planned_set::with_type(Targets::EMPTY, set_type),
            is_extra: false,
            done,
            logged: Some(LocalDateTime::from_millis(MONDAY_9AM + id * DAY)),
        }
    }

    fn lifted(load_kg: i64, reps: u16, rpe_tenths: u8) -> Done {
        Done {
            load: Kg::from_grams(load_kg * 1_000),
            reps: Some(reps),
            rpe: Rpe::from_tenths(rpe_tenths),
            ..Done::EMPTY
        }
    }

    fn straight(id: i64, load_kg: i64, reps: u16, rpe_tenths: u8) -> Set {
        set(id, SetType::Straight, lifted(load_kg, reps, rpe_tenths))
    }

    fn reps(reps: u16) -> Option<NonZeroU16> {
        NonZeroU16::new(reps)
    }

    fn grams(grams: i64) -> Kg {
        Kg::from_grams(grams).unwrap()
    }

    fn heaviest(best: Option<Best>) -> Option<(i64, u16, i64)> {
        match best? {
            Best::Loaded { heaviest, .. } => heaviest.map(|found| {
                (
                    found.load.value.grams() / 1_000,
                    found.reps.get(),
                    found.load.set.get(),
                )
            }),
            Best::MostReps(_) => None,
        }
    }

    fn e1rm_of(best: Option<Best>) -> Option<(Kg, i64)> {
        match best? {
            Best::Loaded { e1rm, .. } => e1rm.map(|found| (found.value, found.set.get())),
            Best::MostReps(_) => None,
        }
    }

    fn exercise(first_target: RepRange) -> SessionExercise {
        SessionExercise {
            id: SessionExerciseId::new(1),
            exercise: ExerciseId::new(1),
            name: "Squat".to_owned(),
            load_step: None,
            sets: vec![Set {
                targets: Targets::Straight {
                    reps: first_target,
                    rpe: None,
                },
                ..straight(100, 0, 0, 0)
            }],
        }
    }

    fn last_time(sets: Vec<Set>) -> LastTime {
        LastTime {
            started: LocalDateTime::from_millis(MONDAY_9AM),
            source: "Upper B".to_owned(),
            sets,
        }
    }

    fn range(from: u8, to: u8) -> RepRange {
        RepRange::new(NonZeroU8::new(from), NonZeroU8::new(to)).unwrap()
    }

    #[test]
    fn n_is_the_first_targets_minimum_then_last_times_first_reps() {
        let last = last_time(vec![straight(1, 100, 6, 80), straight(2, 90, 8, 80)]);
        let missed = last_time(vec![straight(1, 100, 0, 0), straight(2, 90, 8, 80)]);
        for (first_target, last_time, n, why) in [
            (range(3, 5), Some(&last), reps(3), "the target minimum"),
            (range(4, 4), None, reps(4), "an exact target"),
            (RepRange::ANY, Some(&last), reps(6), "no target"),
            (
                RepRange::new(None, NonZeroU8::new(8)).unwrap(),
                Some(&last),
                reps(6),
                "only a maximum",
            ),
            (RepRange::ANY, None, None, "neither"),
            (RepRange::ANY, Some(&missed), None, "a missed first set"),
        ] {
            assert_eq!(at_least(&exercise(first_target), last_time), n, "{why}");
        }
        let mut no_sets = exercise(range(3, 5));
        no_sets.sets.clear();
        assert_eq!(at_least(&no_sets, Some(&last)), None, "no Sets");
    }

    #[test]
    fn best_is_the_heaviest_load_for_n_or_more_full_reps_and_the_highest_e1rm() {
        let sets = [
            straight(1, 100, 5, 80),
            straight(2, 110, 3, 90),
            straight(3, 105, 6, 95),
            straight(4, 95, 12, 90),
        ];
        for (n, found) in [
            (reps(5), Some((105, 5, 3))),
            (reps(3), Some((110, 3, 2))),
            (reps(7), Some((95, 7, 4))),
            (reps(13), None),
            (None, None),
        ] {
            assert_eq!(heaviest(best(&sets, n)), found, "{n:?}");
        }
        assert_eq!(e1rm_of(best(&sets, reps(5))), Some((grams(128_049), 3)));
        assert_eq!(
            describe_best(&best(&sets, reps(5)).unwrap()),
            "105 × 5+ · ≈e1RM 128"
        );
        assert_eq!(describe_best(&best(&sets, None).unwrap()), "≈e1RM 128");
        assert_eq!(
            describe_best(&best(&sets[3..], reps(5)).unwrap()),
            "95 × 5+"
        );
        assert_eq!(best(&sets[3..], reps(13)), None, "nothing to show");
        assert_eq!(best(&[], reps(5)), None);
    }

    #[test]
    fn only_full_reps_count_and_the_activation_does() {
        let myo_rep = set(
            1,
            SetType::MyoRep,
            Done {
                mini_sets: vec![4, 4, 4],
                ..lifted(120, 3, 90)
            },
        );
        let to_failure = set(
            2,
            SetType::ToFailure,
            Done {
                partial_reps: Some(5),
                ..lifted(115, 4, 0)
            },
        );
        let activation = set(3, SetType::MyoRep, lifted(80, 12, 90));
        let missed = straight(4, 200, 0, 100);
        let sets = [myo_rep, to_failure, activation, missed];

        assert_eq!(heaviest(best(&sets, reps(5))), Some((80, 5, 3)));
        assert_eq!(heaviest(best(&sets, reps(4))), Some((115, 4, 2)));
        assert_eq!(
            e1rm_of(best(&sets, reps(5))),
            Some((grams(137_931), 1)),
            "the Activation's"
        );
        assert_eq!(
            e1rm_of(best(&sets[1..], reps(5))),
            Some((grams(132_184), 2)),
            "To Failure is at RPE 10, and the 0-rep set has none"
        );
        assert_eq!(best(&sets[3..], reps(1)), None, "a 0-rep set alone");
    }

    #[test]
    fn without_any_load_best_is_the_most_full_reps() {
        let bodyweight = |id, reps| {
            set(
                id,
                SetType::Straight,
                Done {
                    reps: Some(reps),
                    ..Done::EMPTY
                },
            )
        };
        let sets = [bodyweight(1, 12), bodyweight(2, 15), bodyweight(3, 9)];
        let found = best(&sets, reps(10)).unwrap();
        assert_eq!(
            found,
            Best::MostReps(Held {
                value: 15,
                set: SetId::new(2)
            })
        );
        assert_eq!(describe_best(&found), "15 reps");

        let weighted = [bodyweight(1, 12), straight(2, 10, 8, 0)];
        assert_eq!(heaviest(best(&weighted, reps(8))), Some((10, 8, 2)));
        assert_eq!(heaviest(best(&weighted, reps(10))), None);
    }

    #[test]
    fn ties_go_to_the_most_recent_set() {
        let logged_first = Set {
            logged: Some(LocalDateTime::from_millis(MONDAY_9AM)),
            ..straight(9, 100, 5, 80)
        };
        let sets = [
            straight(1, 100, 5, 80),
            logged_first,
            straight(3, 100, 5, 80),
            straight(2, 100, 5, 80),
        ];
        assert_eq!(heaviest(best(&sets, reps(5))), Some((100, 5, 3)));
        assert_eq!(e1rm_of(best(&sets, reps(5))).map(|(_, set)| set), Some(3));
        let bodyweight = |id, reps| {
            set(
                id,
                SetType::Straight,
                Done {
                    reps: Some(reps),
                    ..Done::EMPTY
                },
            )
        };
        let most = best(
            &[bodyweight(2, 15), bodyweight(5, 15), bodyweight(4, 15)],
            None,
        );
        assert_eq!(
            most,
            Some(Best::MostReps(Held {
                value: 15,
                set: SetId::new(5)
            }))
        );
    }

    #[test]
    fn history_works_out_best_for_the_n_its_exercise_gives() {
        let sets = [straight(1, 100, 3, 80), straight(2, 90, 6, 80)];
        let last = last_time(vec![straight(2, 90, 6, 80)]);
        let found = of(&exercise(RepRange::ANY), Some(last.clone()), &sets);
        assert_eq!(found.last_time, Some(last.clone()));
        assert_eq!(heaviest(found.best), Some((90, 6, 2)));
        let targeted = of(&exercise(range(3, 5)), Some(last), &sets);
        assert_eq!(heaviest(targeted.best), Some((100, 3, 1)));
        assert_eq!(of(&exercise(RepRange::ANY), None, &[]), History::default());
    }

    #[test]
    fn same_as_last_is_the_set_at_the_same_position() {
        let last = last_time(vec![straight(1, 100, 5, 80), straight(2, 90, 8, 80)]);
        let found = |index| same_as_last(Some(&last), index).map(|set| set.id.get());
        assert_eq!(found(0), Some(1));
        assert_eq!(found(1), Some(2));
        assert_eq!(found(2), None);
        assert_eq!(same_as_last(None, 0), None);
    }

    #[test]
    fn last_time_reads_as_its_date_source_and_every_set() {
        let myo_rep = set(
            3,
            SetType::MyoRep,
            Done {
                mini_sets: vec![5, 4, 4],
                ..lifted(60, 14, 90)
            },
        );
        let to_failure = set(
            4,
            SetType::ToFailure,
            Done {
                partial_reps: Some(3),
                ..lifted(40, 12, 0)
            },
        );
        let bodyweight = set(
            5,
            SetType::Straight,
            Done {
                reps: Some(12),
                ..Done::EMPTY
            },
        );
        let last = LastTime {
            sets: vec![
                straight(1, 100, 5, 80),
                Set {
                    done: Done {
                        load: Kg::from_grams(92_500),
                        ..lifted(0, 8, 85)
                    },
                    ..straight(2, 0, 0, 0)
                },
                myo_rep,
                to_failure,
                bodyweight,
            ],
            ..last_time(Vec::new())
        };
        let now = LocalDateTime::from_millis(MONDAY_9AM + 3 * DAY);
        assert_eq!(describe_when(&last, now), "5 Jan · Upper B");
        let next_year = LocalDateTime::from_millis(MONDAY_9AM + 365 * DAY);
        assert_eq!(describe_when(&last, next_year), "5 Jan 2026 · Upper B");
        let sets: Vec<String> = last
            .sets
            .iter()
            .map(|set| describe_set(&set.done))
            .collect();
        assert_eq!(
            sets,
            [
                "100×5 @8",
                "92.5×8 @8.5",
                "60×14 @9 +5,4,4",
                "40×12 +3p",
                "12 reps"
            ]
        );
    }
}
