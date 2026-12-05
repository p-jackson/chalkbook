//! Value types shared by every crate. Constructors, accessors and display
//! formatting only: anything computed lives in a sibling module.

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
