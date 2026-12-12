use std::num::NonZeroU8;

use crate::model::{Kg, Rpe};

/// The most reps the Helms chart has a column for.
pub const MAX_CHART_REPS: u16 = 8;

/// The Load Step a suggested Load is rounded to when the Exercise has none.
pub const NO_LOAD_STEP: Kg = match Kg::from_grams(500) {
    Some(kg) => kg,
    None => panic!("half a kilogram is above zero"),
};

const LOWEST_CHART_RPE_TENTHS: u8 = 70;

const HELMS_2016_TENTHS_OF_A_PERCENT: [[u16; 8]; 7] = [
    [1000, 950, 910, 870, 850, 830, 810, 790],
    [970, 930, 890, 860, 840, 820, 800, 775],
    [950, 910, 870, 850, 830, 810, 790, 760],
    [930, 890, 860, 840, 820, 800, 775, 745],
    [910, 870, 850, 830, 810, 790, 760, 730],
    [890, 860, 840, 820, 800, 775, 745, 715],
    [870, 850, 830, 810, 790, 760, 730, 700],
];

/// The share of a one-rep max that `reps` full reps at `rpe` take, in tenths
/// of a percent, from the Helms et al. 2016 chart (ADR 0002). `None` outside
/// the chart: no reps, more than [`MAX_CHART_REPS`], or an RPE under 7.
pub fn chart_tenths_of_a_percent(reps: u16, rpe: Rpe) -> Option<u16> {
    if rpe.tenths() < LOWEST_CHART_RPE_TENTHS {
        return None;
    }
    let column = usize::from(reps).checked_sub(1)?;
    let row = usize::from((100 - rpe.tenths()) / 5);
    HELMS_2016_TENTHS_OF_A_PERCENT
        .get(row)?
        .get(column)
        .copied()
}

/// A set's e1RM: its Load divided by the chart's share for its reps and RPE,
/// to the nearest gram. `None` without a Load, reps or RPE, or outside the
/// chart.
pub fn estimate(load: Option<Kg>, reps: Option<u16>, rpe: Option<Rpe>) -> Option<Kg> {
    let tenths = i64::from(chart_tenths_of_a_percent(reps?, rpe?)?);
    let grams = load?.grams();
    Kg::from_grams((grams * 1000 + tenths / 2) / tenths)
}

/// An e1RM to the nearest kilogram, as it's shown.
pub fn nearest_kg(e1rm: Kg) -> i64 {
    (e1rm.grams() + 500) / 1000
}

/// An e1RM as shown: always an estimate, to the nearest kilogram, as `≈185`.
pub fn approximately(e1rm: Kg) -> String {
    format!("≈{}", nearest_kg(e1rm))
}

/// The Load a Backoff Set is planned at: `percent` of its reference's e1RM,
/// rounded to the nearest `load_step`, or to [`NO_LOAD_STEP`] when there's
/// none. Halfway rounds up. Never less than one step.
pub fn backoff_load(reference: Kg, percent: NonZeroU8, load_step: Option<Kg>) -> Kg {
    let step = load_step.unwrap_or(NO_LOAD_STEP).grams();
    let exact_hundredths = reference.grams() * i64::from(percent.get());
    let steps = ((exact_hundredths + step * 50) / (step * 100)).max(1);
    Kg::from_grams(steps * step).unwrap_or(NO_LOAD_STEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpe(tenths: u8) -> Rpe {
        Rpe::from_tenths(tenths).unwrap()
    }

    fn kg(grams: i64) -> Option<Kg> {
        Kg::from_grams(grams)
    }

    #[test]
    fn the_chart_matches_helms_2016_table_2() {
        let table: [(u8, [u16; 8]); 7] = [
            (100, [1000, 950, 910, 870, 850, 830, 810, 790]),
            (95, [970, 930, 890, 860, 840, 820, 800, 775]),
            (90, [950, 910, 870, 850, 830, 810, 790, 760]),
            (85, [930, 890, 860, 840, 820, 800, 775, 745]),
            (80, [910, 870, 850, 830, 810, 790, 760, 730]),
            (75, [890, 860, 840, 820, 800, 775, 745, 715]),
            (70, [870, 850, 830, 810, 790, 760, 730, 700]),
        ];
        for (tenths, row) in table {
            for (reps, expected) in (1..).zip(row) {
                assert_eq!(
                    chart_tenths_of_a_percent(reps, rpe(tenths)),
                    Some(expected),
                    "{reps} @{}",
                    rpe(tenths)
                );
            }
        }
    }

    #[test]
    fn sets_outside_the_chart_have_no_share() {
        for (reps, tenths) in [(0, 80), (9, 80), (12, 100), (5, 65), (5, 60)] {
            assert_eq!(
                chart_tenths_of_a_percent(reps, rpe(tenths)),
                None,
                "{reps} @{tenths}"
            );
        }
    }

    #[test]
    fn e1rm_is_the_load_over_the_charts_share() {
        for (load, reps, tenths, e1rm) in [
            (100_000, 1, 100, 100_000),
            (140_000, 3, 90, 160_920),
            (100_000, 5, 80, 123_457),
            (60_000, 8, 70, 85_714),
            (102_500, 8, 100, 129_747),
        ] {
            assert_eq!(
                estimate(kg(load), Some(reps), Some(rpe(tenths))),
                kg(e1rm),
                "{load} × {reps} @{tenths}"
            );
        }
    }

    #[test]
    fn e1rm_needs_a_load_and_reps_and_rpe_inside_the_chart() {
        let load = kg(100_000);
        for (load, reps, rpe) in [
            (load, Some(0), Some(rpe(80))),
            (load, Some(9), Some(rpe(80))),
            (load, Some(5), Some(rpe(65))),
            (None, Some(5), Some(rpe(80))),
            (load, None, Some(rpe(80))),
            (load, Some(5), None),
        ] {
            assert_eq!(estimate(load, reps, rpe), None, "{load:?} {reps:?} {rpe:?}");
        }
    }

    #[test]
    fn e1rm_shows_to_the_nearest_kilogram() {
        for (grams, shown) in [(184_500, "≈185"), (184_499, "≈184"), (160_920, "≈161")] {
            assert_eq!(approximately(kg(grams).unwrap()), shown, "{grams}");
        }
    }

    #[test]
    fn a_backoff_load_rounds_to_the_load_step_or_half_a_kilogram() {
        let percent = |value| NonZeroU8::new(value).unwrap();
        for (reference, pct, step, load) in [
            (183_000, 75, Some(2_500), 137_500),
            (185_000, 75, Some(2_500), 140_000),
            (185_000, 75, Some(1_250), 138_750),
            (185_000, 75, None, 139_000),
            (184_000, 75, None, 138_000),
            (160_920, 85, Some(1_250), 136_250),
            (160_920, 85, None, 137_000),
            (10_000, 1, Some(2_500), 2_500),
        ] {
            let suggested = backoff_load(kg(reference).unwrap(), percent(pct), step.and_then(kg));
            assert_eq!(
                Some(suggested),
                kg(load),
                "{pct}% of {reference} by {step:?}"
            );
        }
    }
}
