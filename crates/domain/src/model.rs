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
    use super::Kg;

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
