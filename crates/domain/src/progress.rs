use crate::{
    e1rm,
    model::{Kg, LocalDateTime, SessionId},
    session::{self, Set},
};

/// The most recent finished Sessions an Exercise's history lists.
pub const RECENT_SESSIONS: usize = 10;

/// One finished Session's filled-in Sets of one Exercise, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastSession {
    pub id: SessionId,
    /// When the Session started.
    pub started: LocalDateTime,
    /// The Session's name: its Workout's, or [`session::AD_HOC_NAME`].
    pub source: String,
    pub sets: Vec<Set>,
}

/// How far back an Exercise's charts go, counted back from now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Range {
    #[default]
    TwelveWeeks,
    SixMonths,
    OneYear,
    All,
}

/// Every [`Range`], in the order they're offered.
pub const RANGES: [Range; 4] = [
    Range::TwelveWeeks,
    Range::SixMonths,
    Range::OneYear,
    Range::All,
];

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// How a [`Range`] is named in a URL's query.
pub fn range_key(range: Range) -> &'static str {
    match range {
        Range::TwelveWeeks => "12w",
        Range::SixMonths => "6m",
        Range::OneYear => "1y",
        Range::All => "all",
    }
}

/// How a [`Range`] is shown.
pub fn range_label(range: Range) -> &'static str {
    match range {
        Range::TwelveWeeks => "12 wk",
        Range::SixMonths => "6 mo",
        Range::OneYear => "1 yr",
        Range::All => "All",
    }
}

/// The [`Range`] named `key`, or the default one for a missing or unknown key.
pub fn parse_range(key: Option<&str>) -> Range {
    RANGES
        .into_iter()
        .find(|range| Some(range_key(*range)) == key)
        .unwrap_or_default()
}

/// The earliest a Session can start and still be in `range` at `now`: 84,
/// 183 or 365 days before. `None` for [`Range::All`].
pub fn range_start(range: Range, now: LocalDateTime) -> Option<LocalDateTime> {
    let days = match range {
        Range::TwelveWeeks => 12 * 7,
        Range::SixMonths => 183,
        Range::OneYear => 365,
        Range::All => return None,
    };
    Some(LocalDateTime::from_millis(
        now.millis().saturating_sub(days * DAY_MILLIS),
    ))
}

/// The highest e1RM of a Session's Sets, from full reps only.
pub fn session_e1rm(sets: &[Set]) -> Option<Kg> {
    sets.iter().filter_map(session::e1rm).max()
}

/// The most full reps in one of a Session's Sets: a Myo-rep Set's Activation,
/// never its Mini-sets or Partial Reps. `None` when no Set has any.
pub fn most_full_reps(sets: &[Set]) -> Option<u16> {
    sets.iter()
        .filter_map(|set| set.done.reps)
        .filter(|reps| *reps > 0)
        .max()
}

/// Volume Load: each Set's Load times its full reps, added up. A Myo-rep Set
/// adds its Mini-set reps, and Partial Reps never count. `None` when no Set
/// with a Load has any reps.
pub fn volume_load(sets: &[Set]) -> Option<Kg> {
    let grams = sets
        .iter()
        .filter_map(|set| {
            let load = set.done.load?.grams();
            let mini_sets: u32 = set.done.mini_sets.iter().copied().map(u32::from).sum();
            let reps = u32::from(set.done.reps.unwrap_or_default()) + mini_sets;
            Some(load.saturating_mul(i64::from(reps)))
        })
        .fold(0_i64, i64::saturating_add);
    Kg::from_grams(grams)
}

/// What an Exercise's Best chart plots for each Session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BestMeasure {
    /// The highest e1RM, when any of the Sets charted has a Load.
    E1rm,
    /// The most full reps, when none has.
    MostReps,
}

/// One Session's value on a chart: `amount` to plot, in grams or reps, `text`
/// as it's labelled, such as `≈128`, and `described` with what it measures,
/// such as `≈e1RM 128`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    pub amount: i64,
    pub text: String,
    pub described: String,
}

/// One Session on a chart. Without a `value` it's a gap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub session: SessionId,
    pub started: LocalDateTime,
    pub source: String,
    pub value: Option<Value>,
}

/// An Exercise's charts over a [`Range`], one point per Session, oldest
/// first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charts {
    pub best_measure: BestMeasure,
    pub best: Vec<Point>,
    /// `None` when no Set charted has a Load.
    pub volume_load: Option<Vec<Point>>,
}

/// The charts of the `sessions` that started in `range` at `now`.
pub fn charts(sessions: &[PastSession], range: Range, now: LocalDateTime) -> Charts {
    let start = range_start(range, now);
    let mut charted: Vec<&PastSession> = sessions
        .iter()
        .filter(|past| start.is_none_or(|start| past.started >= start))
        .collect();
    charted.sort_by_key(|past| (past.started, past.id));
    let loaded = charted
        .iter()
        .flat_map(|past| &past.sets)
        .any(|set| set.done.load.is_some());
    let points = |value: &dyn Fn(&[Set]) -> Option<Value>| -> Vec<Point> {
        charted
            .iter()
            .map(|past| Point {
                session: past.id,
                started: past.started,
                source: past.source.clone(),
                value: value(&past.sets),
            })
            .collect()
    };
    if loaded {
        Charts {
            best_measure: BestMeasure::E1rm,
            best: points(&|sets| {
                session_e1rm(sets).map(|e1rm| Value {
                    amount: e1rm.grams(),
                    text: e1rm::approximately(e1rm),
                    described: format!("≈e1RM {}", e1rm::nearest_kg(e1rm)),
                })
            }),
            volume_load: Some(points(&|sets| {
                volume_load(sets).map(|volume| Value {
                    amount: volume.grams(),
                    text: describe_volume_load(volume),
                    described: format!("Volume Load {} kg", describe_volume_load(volume)),
                })
            })),
        }
    } else {
        Charts {
            best_measure: BestMeasure::MostReps,
            best: points(&|sets| {
                most_full_reps(sets).map(|reps| Value {
                    amount: i64::from(reps),
                    text: reps.to_string(),
                    described: format!("{reps} reps"),
                })
            }),
            volume_load: None,
        }
    }
}

/// A Volume Load as it's labelled: to the nearest kilogram, with thousands
/// separated, as `12,450`.
pub fn describe_volume_load(volume: Kg) -> String {
    let kg = (volume.grams() + 500) / 1000;
    let digits = kg.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Rpe, SetId, SetType},
        planned_set::{self, Targets},
        session::Done,
    };

    const MONDAY_9AM: i64 = 1_767_603_600_000;

    fn at(days_ago: i64) -> LocalDateTime {
        LocalDateTime::from_millis(MONDAY_9AM - days_ago * DAY_MILLIS)
    }

    fn set(set_type: SetType, done: Done) -> Set {
        Set {
            id: SetId::new(1),
            targets: planned_set::with_type(Targets::EMPTY, set_type),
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

    fn straight(load_grams: i64, reps: u16, rpe_tenths: u8) -> Set {
        set(SetType::Straight, lifted(load_grams, reps, rpe_tenths))
    }

    fn bodyweight(reps: u16) -> Set {
        set(
            SetType::Straight,
            Done {
                reps: Some(reps),
                ..Done::EMPTY
            },
        )
    }

    fn past(id: i64, days_ago: i64, sets: Vec<Set>) -> PastSession {
        PastSession {
            id: SessionId::new(id),
            started: at(days_ago),
            source: "Upper B".to_owned(),
            sets,
        }
    }

    fn kg(grams: i64) -> Option<Kg> {
        Kg::from_grams(grams)
    }

    fn amounts(points: &[Point]) -> Vec<Option<i64>> {
        points
            .iter()
            .map(|point| point.value.as_ref().map(|value| value.amount))
            .collect()
    }

    fn described(points: &[Point]) -> Vec<Option<&str>> {
        points
            .iter()
            .map(|point| point.value.as_ref().map(|value| value.described.as_str()))
            .collect()
    }

    fn texts(points: &[Point]) -> Vec<Option<&str>> {
        points
            .iter()
            .map(|point| point.value.as_ref().map(|value| value.text.as_str()))
            .collect()
    }

    #[test]
    fn volume_load_is_load_times_full_reps_with_mini_sets_and_never_partial_reps() {
        let myo_rep = set(
            SetType::MyoRep,
            Done {
                mini_sets: vec![5, 4, 4],
                ..lifted(60_000, 14, 90)
            },
        );
        let to_failure = set(
            SetType::ToFailure,
            Done {
                partial_reps: Some(3),
                ..lifted(40_000, 12, 0)
            },
        );
        for (sets, volume, why) in [
            (vec![straight(100_000, 5, 80)], kg(500_000), "one Set"),
            (
                vec![straight(100_000, 5, 80), straight(92_500, 8, 85)],
                kg(1_240_000),
                "added up",
            ),
            (vec![myo_rep], kg(1_620_000), "Activation and Mini-sets"),
            (vec![to_failure], kg(480_000), "no Partial Reps"),
            (
                vec![straight(100_000, 5, 0), bodyweight(12)],
                kg(500_000),
                "a Set without a Load adds nothing",
            ),
            (vec![bodyweight(12)], None, "no Load"),
            (vec![straight(200_000, 0, 100)], None, "a missed attempt"),
            (Vec::new(), None, "no Sets"),
        ] {
            assert_eq!(volume_load(&sets), volume, "{why}");
        }
    }

    #[test]
    fn a_sessions_best_is_its_highest_e1rm_or_most_full_reps() {
        let myo_rep = set(
            SetType::MyoRep,
            Done {
                mini_sets: vec![4, 4, 4],
                ..lifted(120_000, 3, 90)
            },
        );
        let to_failure = set(
            SetType::ToFailure,
            Done {
                partial_reps: Some(5),
                ..lifted(100_000, 6, 0)
            },
        );
        assert_eq!(
            session_e1rm(&[straight(100_000, 5, 80), straight(140_000, 3, 90)]),
            kg(160_920)
        );
        assert_eq!(
            session_e1rm(std::slice::from_ref(&myo_rep)),
            kg(137_931),
            "the Activation's"
        );
        assert_eq!(
            session_e1rm(std::slice::from_ref(&to_failure)),
            kg(120_482),
            "at RPE 10"
        );
        for (sets, why) in [
            (vec![straight(100_000, 5, 0)], "no RPE"),
            (
                vec![straight(100_000, 12, 90)],
                "too many reps for the chart",
            ),
            (vec![straight(200_000, 0, 100)], "a missed attempt"),
            (vec![bodyweight(12)], "no Load"),
        ] {
            assert_eq!(session_e1rm(&sets), None, "{why}");
        }

        assert_eq!(most_full_reps(&[bodyweight(12), bodyweight(15)]), Some(15));
        assert_eq!(most_full_reps(&[myo_rep]), Some(3), "never the Mini-sets");
        assert_eq!(most_full_reps(&[to_failure]), Some(6), "never Partial Reps");
        assert_eq!(most_full_reps(&[bodyweight(0)]), None);
    }

    #[test]
    fn charts_plot_each_session_in_range_oldest_first_with_gaps() {
        let sessions = [
            past(
                4,
                1,
                vec![straight(100_000, 5, 80), straight(100_000, 5, 0)],
            ),
            past(3, 8, vec![straight(100_000, 12, 0)]),
            past(2, 15, vec![straight(140_000, 3, 90)]),
            past(1, 120, vec![straight(90_000, 5, 80)]),
        ];
        let now = at(0);

        let recent = charts(&sessions, Range::TwelveWeeks, now);

        assert_eq!(recent.best_measure, BestMeasure::E1rm);
        let ids: Vec<i64> = recent
            .best
            .iter()
            .map(|point| point.session.get())
            .collect();
        assert_eq!(ids, [2, 3, 4]);
        assert_eq!(texts(&recent.best), [Some("≈161"), None, Some("≈123")]);
        assert_eq!(amounts(&recent.best), [Some(160_920), None, Some(123_457)]);
        let volume = recent.volume_load.unwrap();
        assert_eq!(texts(&volume), [Some("420"), Some("1,200"), Some("1,000")]);
        assert_eq!(
            described(&recent.best),
            [Some("≈e1RM 161"), None, Some("≈e1RM 123")]
        );
        assert_eq!(described(&volume)[1], Some("Volume Load 1,200 kg"));

        let all = charts(&sessions, Range::All, now);
        assert_eq!(all.best.len(), 4);
        assert_eq!(all.best[0].started, at(120));
        assert_eq!(charts(&sessions, Range::SixMonths, now).best.len(), 4);
        assert_eq!(charts(&[], Range::All, now).best, Vec::<Point>::new());
    }

    #[test]
    fn without_any_load_the_best_chart_plots_the_most_full_reps_and_theres_no_volume_load() {
        let sessions = [
            past(1, 3, vec![bodyweight(12), bodyweight(10)]),
            past(2, 1, vec![bodyweight(15)]),
        ];

        let found = charts(&sessions, Range::TwelveWeeks, at(0));

        assert_eq!(found.best_measure, BestMeasure::MostReps);
        assert_eq!(texts(&found.best), [Some("12"), Some("15")]);
        assert_eq!(described(&found.best), [Some("12 reps"), Some("15 reps")]);
        assert_eq!(found.volume_load, None);
    }

    #[test]
    fn ranges_count_back_from_now_and_read_from_their_key() {
        let now = at(0);
        assert_eq!(range_start(Range::TwelveWeeks, now), Some(at(84)));
        assert_eq!(range_start(Range::SixMonths, now), Some(at(183)));
        assert_eq!(range_start(Range::OneYear, now), Some(at(365)));
        assert_eq!(range_start(Range::All, now), None);
        for range in RANGES {
            assert_eq!(parse_range(Some(range_key(range))), range);
        }
        for key in [None, Some(""), Some("2y"), Some("ALL")] {
            assert_eq!(parse_range(key), Range::TwelveWeeks, "{key:?}");
        }
        let sessions = [
            past(1, 84, vec![bodyweight(5)]),
            past(2, 85, vec![bodyweight(6)]),
        ];
        let found = charts(&sessions, Range::TwelveWeeks, now);
        assert_eq!(texts(&found.best), [Some("5")], "the start is in range");
    }

    #[test]
    fn volume_loads_read_to_the_nearest_kilogram_in_thousands() {
        for (grams, shown) in [
            (500_000, "500"),
            (1_240_000, "1,240"),
            (12_450_499, "12,450"),
            (999_500, "1,000"),
            (1_234_567_000, "1,234,567"),
        ] {
            assert_eq!(describe_volume_load(kg(grams).unwrap()), shown, "{grams}");
        }
    }
}
