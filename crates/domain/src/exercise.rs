use crate::model::{ExerciseId, Kg};

/// The most characters an Exercise's name may have.
pub const NAME_MAX_CHARS: usize = 100;

/// One of a user's Exercises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exercise {
    pub id: ExerciseId,
    pub name: String,
    pub load_step: Option<Kg>,
    /// Hidden wherever an Exercise is picked, with its history kept.
    pub archived: bool,
}

/// An Exercise's name as stored: trimmed, with each run of whitespace collapsed
/// to one space.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExerciseName(String);

/// Why an Exercise's name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseNameError {
    /// Nothing but whitespace.
    Blank,
    /// More than [`NAME_MAX_CHARS`] characters.
    TooLong,
}

impl ExerciseName {
    /// Normalizes `input` and checks its length.
    pub fn parse(input: &str) -> Result<Self, ExerciseNameError> {
        let name = input.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            Err(ExerciseNameError::Blank)
        } else if name.chars().count() > NAME_MAX_CHARS {
            Err(ExerciseNameError::TooLong)
        } else {
            Ok(Self(name))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

const BARBELL: Option<Kg> = Kg::from_grams(1_250);
const DUMBBELL: Option<Kg> = Kg::from_grams(2_000);
const MACHINE: Option<Kg> = Kg::from_grams(5_000);
const BODYWEIGHT: Option<Kg> = None;

const STARTERS: [(&str, Option<Kg>); 32] = [
    ("Squat", BARBELL),
    ("Front Squat", BARBELL),
    ("Pause Squat", BARBELL),
    ("Pin Squat", BARBELL),
    ("Tempo Squat", BARBELL),
    ("Bench Press", BARBELL),
    ("Pause Bench Press", BARBELL),
    ("Close-Grip Bench Press", BARBELL),
    ("Incline Bench Press", BARBELL),
    ("Deadlift", BARBELL),
    ("Pause Deadlift", BARBELL),
    ("Romanian Deadlift", BARBELL),
    ("Overhead Press", BARBELL),
    ("Barbell Row", BARBELL),
    ("Hip Thrust", BARBELL),
    ("Dumbbell Bench Press", DUMBBELL),
    ("Dumbbell Shoulder Press", DUMBBELL),
    ("Dumbbell Row", DUMBBELL),
    ("Dumbbell Curl", DUMBBELL),
    ("Lateral Raise", DUMBBELL),
    ("Bulgarian Split Squat", DUMBBELL),
    ("Leg Press", MACHINE),
    ("Hack Squat", MACHINE),
    ("Leg Extension", MACHINE),
    ("Leg Curl", MACHINE),
    ("Calf Raise", MACHINE),
    ("Lat Pulldown", MACHINE),
    ("Cable Row", MACHINE),
    ("Triceps Pushdown", MACHINE),
    ("Pull-Up", BODYWEIGHT),
    ("Dip", BODYWEIGHT),
    ("Back Extension", BODYWEIGHT),
];

/// The names and Load Steps of the Exercises a new user starts with. They're
/// copied into the user's own list at sign-up, so changing them here never
/// reaches existing users.
pub fn starters() -> impl Iterator<Item = (ExerciseName, Option<Kg>)> {
    STARTERS
        .into_iter()
        .map(|(name, load_step)| (ExerciseName(name.to_owned()), load_step))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn names_are_trimmed_and_their_whitespace_collapsed() {
        for (input, stored) in [
            ("Squat", "Squat"),
            ("  Paused   Squat\n", "Paused Squat"),
            ("Paused\t\u{a0}Squat", "Paused Squat"),
            ("développé couché", "développé couché"),
        ] {
            let name = ExerciseName::parse(input);
            assert_eq!(name, Ok(ExerciseName(stored.to_owned())), "{input:?}");
        }
    }

    #[test]
    fn blank_names_are_refused() {
        for input in ["", "   ", "\n\t"] {
            let name = ExerciseName::parse(input);
            assert_eq!(name, Err(ExerciseNameError::Blank), "{input:?}");
        }
    }

    #[test]
    fn names_are_at_most_100_characters_once_collapsed() {
        let longest = "é".repeat(NAME_MAX_CHARS);
        assert!(ExerciseName::parse(&format!("  {longest}  ")).is_ok());
        assert_eq!(
            ExerciseName::parse(&format!("{longest}x")),
            Err(ExerciseNameError::TooLong)
        );
    }

    #[test]
    fn starter_names_are_already_normalized_and_differ_in_more_than_case() {
        let mut seen = HashSet::new();
        for (name, _) in starters() {
            assert_eq!(ExerciseName::parse(name.as_str()).as_ref(), Ok(&name));
            assert!(seen.insert(name.as_str().to_lowercase()), "{name:?}");
        }
    }

    #[test]
    fn starters_come_with_their_equipments_usual_load_step() {
        for (name, expected) in [
            ("Squat", Some("1.25")),
            ("Dumbbell Row", Some("2")),
            ("Leg Press", Some("5")),
            ("Pull-Up", None),
        ] {
            let load_step = starters()
                .find(|(starter, _)| starter.as_str() == name)
                .map(|(_, load_step)| load_step.map(|kg| kg.to_string()));
            assert_eq!(load_step, Some(expected.map(str::to_owned)), "{name}");
        }
    }
}
