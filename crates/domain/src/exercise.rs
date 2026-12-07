use crate::{
    model::{ExerciseId, Kg},
    name::{self, NameError},
};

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

impl ExerciseName {
    /// Normalizes `input` and checks its length.
    pub fn parse(input: &str) -> Result<Self, NameError> {
        name::normalize(input).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The Exercises whose names contain `query`, ignoring case and surrounding or
/// repeated whitespace, in the order given. A blank query finds them all.
pub fn search(exercises: Vec<Exercise>, query: &str) -> Vec<Exercise> {
    let query = name::collapse_whitespace(query).to_lowercase();
    exercises
        .into_iter()
        .filter(|exercise| exercise.name.to_lowercase().contains(&query))
        .collect()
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

    fn found(query: &str) -> Vec<String> {
        let exercises = ["Bench Press", "Paused Squat", "Développé", "squat"]
            .into_iter()
            .zip(1..)
            .map(|(name, id)| Exercise {
                id: ExerciseId::new(id),
                name: name.to_owned(),
                load_step: None,
                archived: false,
            })
            .collect();
        search(exercises, query)
            .into_iter()
            .map(|exercise| exercise.name)
            .collect()
    }

    #[test]
    fn searching_matches_any_part_of_a_name_ignoring_case() {
        for (query, names) in [
            ("SQUAT", &["Paused Squat", "squat"][..]),
            ("  paused   sq ", &["Paused Squat"]),
            ("DÉV", &["Développé"]),
            ("deadlift", &[]),
        ] {
            assert_eq!(found(query), names, "{query:?}");
        }
        assert_eq!(found(" ").len(), 4);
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
