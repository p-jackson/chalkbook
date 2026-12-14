use crate::{
    model::{ExerciseId, PlannedExerciseId, PlannedSetId, WorkoutId},
    name::{self, NameError},
    planned_set::Targets,
};

/// One of a user's Workouts, without its plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workout {
    pub id: WorkoutId,
    pub name: String,
    /// The Workout that usually follows it, which may be itself.
    pub next: Option<NextWorkout>,
    /// An archived Workout can't be begun or be another's next.
    pub archived: bool,
}

/// The Workout another one points to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextWorkout {
    pub id: WorkoutId,
    pub name: String,
}

/// What Today suggests beginning: the next of the Workout behind the most
/// recently finished Session. It never looks back past that Session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextUp {
    /// There's no finished Session, or its Workout has no next.
    Nothing,
    /// The most recently finished Session was ad hoc.
    AfterAdHoc,
    Workout {
        id: WorkoutId,
        /// The name of the Workout it follows.
        after: String,
    },
}

/// A Workout with everything it prescribes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub workout: Workout,
    /// In the Workout's order.
    pub exercises: Vec<PlannedExercise>,
}

/// One exercise in a Workout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedExercise {
    pub id: PlannedExerciseId,
    pub exercise: ExerciseId,
    /// The Exercise's name.
    pub name: String,
    /// In order.
    pub sets: Vec<PlannedSet>,
}

/// One set a Planned Exercise prescribes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedSet {
    pub id: PlannedSetId,
    pub targets: Targets,
}

/// Which way Edit mode moves something in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Toward the start.
    Up,
    /// Toward the end.
    Down,
}

/// A Workout's name as stored: trimmed, with each run of whitespace collapsed to
/// one space.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorkoutName(String);

impl WorkoutName {
    /// Normalizes `input` and checks its length.
    pub fn parse(input: &str) -> Result<Self, NameError> {
        name::normalize(input).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
