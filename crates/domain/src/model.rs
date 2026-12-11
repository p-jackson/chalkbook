use std::fmt;

/// The id of a user: the owner every user-data query filters on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UserId(i64);

impl UserId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of one of a user's Exercises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExerciseId(i64);

impl ExerciseId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of one of a user's Workouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkoutId(i64);

impl WorkoutId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of a Planned Exercise in one of a user's Workouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlannedExerciseId(i64);

impl PlannedExerciseId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of a Planned Set of one of a user's Planned Exercises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlannedSetId(i64);

impl PlannedSetId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of one of a user's Sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(i64);

impl SessionId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of a Session Exercise in one of a user's Sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionExerciseId(i64);

impl SessionExerciseId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// The id of a Set of one of a user's Session Exercises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SetId(i64);

impl SetId {
    pub const fn new(id: i64) -> Self {
        Self(id)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

/// What kind of Set a Set or Planned Set is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SetType {
    Straight,
    Backoff,
    MyoRep,
    ToFailure,
}

impl SetType {
    /// Every Set Type, in the order they're offered.
    pub const ALL: [Self; 4] = [Self::Straight, Self::Backoff, Self::MyoRep, Self::ToFailure];

    /// Its name as shown.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Backoff => "Backoff",
            Self::MyoRep => "Myo-rep",
            Self::ToFailure => "To Failure",
        }
    }

    /// Its stable name, as stored and as sent by forms.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Backoff => "backoff",
            Self::MyoRep => "myo_rep",
            Self::ToFailure => "to_failure",
        }
    }

    /// The Set Type whose [`key`](Self::key) is `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|set_type| set_type.key() == key)
    }
}

/// How hard a Set was, or should be: from 6 to 10 in half steps, held as tenths
/// and shown without a trailing zero (`8`, `8.5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rpe(u8);

impl Rpe {
    /// `None` unless `tenths` is from 60 to 100 in steps of 5.
    pub const fn from_tenths(tenths: u8) -> Option<Self> {
        if tenths >= 60 && tenths <= 100 && tenths.is_multiple_of(5) {
            Some(Self(tenths))
        } else {
            None
        }
    }

    pub const fn tenths(self) -> u8 {
        self.0
    }

    /// Every RPE, easiest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (60..=100).filter_map(Self::from_tenths)
    }
}

impl fmt::Display for Rpe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0 / 10;
        match self.0 % 10 {
            0 => write!(f, "{whole}"),
            half => write!(f, "{whole}.{half}"),
        }
    }
}

/// A Load or a Load Step: a weight above zero, held as whole grams and shown in
/// kg with trailing zeros trimmed (`102.5`). [`kg::parse`](crate::kg::parse)
/// reads one as typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kg(i64);

impl Kg {
    /// `None` unless `grams` is above zero.
    pub const fn from_grams(grams: i64) -> Option<Self> {
        if grams > 0 { Some(Self(grams)) } else { None }
    }

    pub const fn grams(self) -> i64 {
        self.0
    }
}

impl fmt::Display for Kg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0 / 1000;
        let thousandths = format!("{:03}", self.0 % 1000);
        let decimals = thousandths.trim_end_matches('0');
        if decimals.is_empty() {
            write!(f, "{whole}")
        } else {
            write!(f, "{whole}.{decimals}")
        }
    }
}

/// A true UTC instant from the [`Clock`](crate::clock::Clock), in milliseconds since
/// the Unix epoch. Used for system bookkeeping: expiry, `created_at`, `archived_at`,
/// `deleted_at`. Never compare one with a [`LocalDateTime`] (ADR 0008).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(i64);

impl Instant {
    pub const fn from_unix_millis(millis: i64) -> Self {
        Self(millis)
    }

    pub const fn unix_millis(self) -> i64 {
        self.0
    }
}

/// A floating wall-clock time: what the person saw on their clock, stored in
/// milliseconds as if it were UTC and never converted (ADR 0008). Used for times
/// the person sees, in columns ending `_local`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalDateTime(i64);

impl LocalDateTime {
    pub const fn from_millis(millis: i64) -> Self {
        Self(millis)
    }

    pub const fn millis(self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Kg, Rpe, SetType};

    #[test]
    fn rpes_run_from_6_to_10_in_half_steps() {
        let shown: Vec<String> = Rpe::all().map(|rpe| rpe.to_string()).collect();
        assert_eq!(
            shown,
            ["6", "6.5", "7", "7.5", "8", "8.5", "9", "9.5", "10"]
        );
        for tenths in [0, 55, 61, 84, 105] {
            assert_eq!(Rpe::from_tenths(tenths), None, "{tenths}");
        }
    }

    #[test]
    fn set_types_read_back_from_their_keys() {
        for set_type in SetType::ALL {
            assert_eq!(SetType::from_key(set_type.key()), Some(set_type));
        }
        assert_eq!(SetType::from_key("Straight"), None);
    }

    #[test]
    fn kg_show_without_trailing_zeros() {
        for (grams, shown) in [
            (1, "0.001"),
            (10, "0.01"),
            (500, "0.5"),
            (1_000, "1"),
            (1_250, "1.25"),
            (10_000, "10"),
            (100_050, "100.05"),
            (102_500, "102.5"),
        ] {
            let kg = Kg::from_grams(grams).map(|kg| kg.to_string());
            assert_eq!(kg.as_deref(), Some(shown), "{grams}");
        }
    }

    #[test]
    fn kg_are_above_zero() {
        assert_eq!(Kg::from_grams(0), None);
        assert_eq!(Kg::from_grams(-1_000), None);
    }
}
