use std::num::NonZeroU8;

use domain::{
    model::{PlannedExerciseId, PlannedSetId, Rpe, SetType, UserId},
    planned_set::{RepRange, Targets},
    workout::{Direction, PlannedSet},
};
use sqlx::SqliteConnection;

use crate::{Error, WriteTx};

struct Row {
    id: i64,
    set_type: String,
    target_reps_min: Option<i64>,
    target_reps_max: Option<i64>,
    target_rpe_x10: Option<i64>,
    target_backoff_pct: Option<i64>,
    target_mini_reps: Option<i64>,
    target_mini_count: Option<i64>,
}

impl TryFrom<Row> for PlannedSet {
    type Error = Error;

    fn try_from(row: Row) -> Result<Self, Error> {
        let targets = TargetColumns {
            set_type: row.set_type,
            reps_min: row.target_reps_min,
            reps_max: row.target_reps_max,
            rpe_x10: row.target_rpe_x10,
            backoff_pct: row.target_backoff_pct,
            mini_reps: row.target_mini_reps,
            mini_count: row.target_mini_count,
        }
        .targets()
        .ok_or_else(|| {
            Error::Decode(format!("planned set {} has invalid targets", row.id).into())
        })?;
        Ok(Self {
            id: PlannedSetId::new(row.id),
            targets,
        })
    }
}

pub(crate) struct TargetColumns {
    pub(crate) set_type: String,
    pub(crate) reps_min: Option<i64>,
    pub(crate) reps_max: Option<i64>,
    pub(crate) rpe_x10: Option<i64>,
    pub(crate) backoff_pct: Option<i64>,
    pub(crate) mini_reps: Option<i64>,
    pub(crate) mini_count: Option<i64>,
}

impl TargetColumns {
    pub(crate) fn targets(&self) -> Option<Targets> {
        let reps = RepRange::new(count(self.reps_min), count(self.reps_max))?;
        let rpe = self
            .rpe_x10
            .and_then(|tenths| u8::try_from(tenths).ok())
            .and_then(Rpe::from_tenths);
        Some(match SetType::from_key(&self.set_type)? {
            SetType::Straight => Targets::Straight { reps, rpe },
            SetType::Backoff => Targets::Backoff {
                reps,
                rpe,
                percent: count(self.backoff_pct),
            },
            SetType::MyoRep => Targets::MyoRep {
                reps,
                rpe,
                mini_reps: count(self.mini_reps),
                mini_count: count(self.mini_count),
            },
            SetType::ToFailure => Targets::ToFailure { reps },
        })
    }
}

fn count(value: Option<i64>) -> Option<NonZeroU8> {
    NonZeroU8::new(u8::try_from(value?).ok()?)
}

pub(crate) struct Columns {
    pub(crate) set_type: &'static str,
    pub(crate) reps_min: Option<u8>,
    pub(crate) reps_max: Option<u8>,
    pub(crate) rpe_x10: Option<u8>,
    pub(crate) backoff_pct: Option<u8>,
    pub(crate) mini_reps: Option<u8>,
    pub(crate) mini_count: Option<u8>,
}

impl From<Targets> for Columns {
    fn from(targets: Targets) -> Self {
        let (backoff_pct, mini_reps, mini_count) = match targets {
            Targets::Straight { .. } | Targets::ToFailure { .. } => (None, None, None),
            Targets::Backoff { percent, .. } => (percent, None, None),
            Targets::MyoRep {
                mini_reps,
                mini_count,
                ..
            } => (None, mini_reps, mini_count),
        };
        Self {
            set_type: targets.set_type().key(),
            reps_min: targets.reps().from().map(NonZeroU8::get),
            reps_max: targets.reps().to().map(NonZeroU8::get),
            rpe_x10: targets.rpe().map(Rpe::tenths),
            backoff_pct: backoff_pct.map(NonZeroU8::get),
            mini_reps: mini_reps.map(NonZeroU8::get),
            mini_count: mini_count.map(NonZeroU8::get),
        }
    }
}

pub(crate) async fn of(
    conn: &mut SqliteConnection,
    user: i64,
    planned_exercise: i64,
) -> Result<Vec<PlannedSet>, Error> {
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", set_type, target_reps_min, target_reps_max, target_rpe_x10,
            target_backoff_pct, target_mini_reps, target_mini_count
        FROM planned_sets WHERE user_id = ? AND planned_exercise_id = ?
        ORDER BY position"#,
        user,
        planned_exercise,
    )
    .fetch_all(conn)
    .await?;
    rows.into_iter().map(PlannedSet::try_from).collect()
}

/// A Planned Set's targets, read inside the transaction that will change them.
pub async fn targets(
    tx: &mut WriteTx,
    user: UserId,
    set: PlannedSetId,
) -> Result<Option<Targets>, Error> {
    let (user, set) = (user.get(), set.get());
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id AS "id!", set_type, target_reps_min, target_reps_max, target_rpe_x10,
            target_backoff_pct, target_mini_reps, target_mini_count
        FROM planned_sets WHERE user_id = ? AND id = ?"#,
        user,
        set,
    )
    .fetch_optional(tx.conn())
    .await?;
    row.map(|row| PlannedSet::try_from(row).map(|set| set.targets))
        .transpose()
}

/// Adds a Planned Set to the end of a Planned Exercise. Returns `None`, adding
/// nothing, unless the user has that Planned Exercise.
pub async fn add(
    tx: &mut WriteTx,
    user: UserId,
    planned_exercise: PlannedExerciseId,
    targets: Targets,
) -> Result<Option<PlannedSetId>, Error> {
    let (user, planned_exercise) = (user.get(), planned_exercise.get());
    let columns = Columns::from(targets);
    let id = sqlx::query_scalar!(
        r#"INSERT INTO planned_sets (
            user_id, planned_exercise_id, position, set_type, target_reps_min, target_reps_max,
            target_rpe_x10, target_backoff_pct, target_mini_reps, target_mini_count
        )
        SELECT user_id, id, (
            SELECT coalesce(max(position), 0) + 1 FROM planned_sets
            WHERE planned_exercise_id = planned_exercises.id
        ), ?, ?, ?, ?, ?, ?, ?
        FROM planned_exercises WHERE user_id = ? AND id = ?
        RETURNING id AS "id!: i64""#,
        columns.set_type,
        columns.reps_min,
        columns.reps_max,
        columns.rpe_x10,
        columns.backoff_pct,
        columns.mini_reps,
        columns.mini_count,
        user,
        planned_exercise,
    )
    .fetch_optional(tx.conn())
    .await?;
    Ok(id.map(PlannedSetId::new))
}

/// Adds a copy of a Planned Exercise's last Planned Set to its end, or an empty
/// Straight one if it has none. Returns `None` unless the user has that Planned
/// Exercise.
pub async fn add_like_last(
    tx: &mut WriteTx,
    user: UserId,
    planned_exercise: PlannedExerciseId,
) -> Result<Option<PlannedSetId>, Error> {
    let sets = of(tx.conn(), user.get(), planned_exercise.get()).await?;
    let targets = sets.last().map_or(Targets::EMPTY, |last| last.targets);
    add(tx, user, planned_exercise, targets).await
}

/// Replaces a Planned Set's type and targets. Returns whether the user has it.
pub async fn update(
    tx: &mut WriteTx,
    user: UserId,
    set: PlannedSetId,
    targets: Targets,
) -> Result<bool, Error> {
    let (user, set) = (user.get(), set.get());
    let columns = Columns::from(targets);
    let updated = sqlx::query!(
        "UPDATE planned_sets SET set_type = ?, target_reps_min = ?, target_reps_max = ?,
            target_rpe_x10 = ?, target_backoff_pct = ?, target_mini_reps = ?,
            target_mini_count = ?
        WHERE user_id = ? AND id = ?",
        columns.set_type,
        columns.reps_min,
        columns.reps_max,
        columns.rpe_x10,
        columns.backoff_pct,
        columns.mini_reps,
        columns.mini_count,
        user,
        set,
    )
    .execute(tx.conn())
    .await?;
    Ok(updated.rows_affected() == 1)
}

/// Adds a copy of a Planned Set right after it, and returns the copy. Returns
/// `None` unless the user has that Planned Set.
pub async fn duplicate(
    tx: &mut WriteTx,
    user: UserId,
    set: PlannedSetId,
) -> Result<Option<PlannedSetId>, Error> {
    let (user, set) = (user.get(), set.get());
    let Some(original) = sqlx::query!(
        "SELECT planned_exercise_id, position FROM planned_sets WHERE user_id = ? AND id = ?",
        user,
        set,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(None);
    };
    sqlx::query!(
        "UPDATE planned_sets SET position = -(position + 1)
        WHERE user_id = ? AND planned_exercise_id = ? AND position > ?",
        user,
        original.planned_exercise_id,
        original.position,
    )
    .execute(tx.conn())
    .await?;
    sqlx::query!(
        "UPDATE planned_sets SET position = -position
        WHERE user_id = ? AND planned_exercise_id = ? AND position < 0",
        user,
        original.planned_exercise_id,
    )
    .execute(tx.conn())
    .await?;
    let copy = sqlx::query_scalar!(
        r#"INSERT INTO planned_sets (
            user_id, planned_exercise_id, position, set_type, target_reps_min, target_reps_max,
            target_rpe_x10, target_backoff_pct, target_mini_reps, target_mini_count
        )
        SELECT user_id, planned_exercise_id, position + 1, set_type, target_reps_min,
            target_reps_max, target_rpe_x10, target_backoff_pct, target_mini_reps,
            target_mini_count
        FROM planned_sets WHERE user_id = ? AND id = ?
        RETURNING id AS "id!: i64""#,
        user,
        set,
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(Some(PlannedSetId::new(copy)))
}

/// Moves a Planned Set one place within its Planned Exercise. At the end it's
/// already at, nothing changes. Returns whether the user has it.
pub async fn shift(
    tx: &mut WriteTx,
    user: UserId,
    set: PlannedSetId,
    direction: Direction,
) -> Result<bool, Error> {
    let (user, id) = (user.get(), set.get());
    let Some(moving) = sqlx::query!(
        "SELECT planned_exercise_id, position FROM planned_sets WHERE user_id = ? AND id = ?",
        user,
        id,
    )
    .fetch_optional(tx.conn())
    .await?
    else {
        return Ok(false);
    };
    let sign = crate::position_sign(direction);
    let neighbour = sqlx::query!(
        r#"SELECT id AS "id!", position FROM planned_sets
        WHERE user_id = ?1 AND planned_exercise_id = ?2 AND position * ?3 > ?4 * ?3
        ORDER BY position * ?3 LIMIT 1"#,
        user,
        moving.planned_exercise_id,
        sign,
        moving.position,
    )
    .fetch_optional(tx.conn())
    .await?;
    if let Some(neighbour) = neighbour {
        set_position(tx, user, id, -moving.position).await?;
        set_position(tx, user, neighbour.id, moving.position).await?;
        set_position(tx, user, id, neighbour.position).await?;
    }
    Ok(true)
}

/// Deletes a Planned Set. Returns whether the user had it.
pub async fn delete(tx: &mut WriteTx, user: UserId, set: PlannedSetId) -> Result<bool, Error> {
    let (user, set) = (user.get(), set.get());
    let deleted = sqlx::query!(
        "DELETE FROM planned_sets WHERE user_id = ? AND id = ?",
        user,
        set,
    )
    .execute(tx.conn())
    .await?;
    Ok(deleted.rows_affected() == 1)
}

async fn set_position(tx: &mut WriteTx, user: i64, id: i64, position: i64) -> Result<(), Error> {
    sqlx::query!(
        "UPDATE planned_sets SET position = ? WHERE user_id = ? AND id = ?",
        position,
        user,
        id,
    )
    .execute(tx.conn())
    .await?;
    Ok(())
}
