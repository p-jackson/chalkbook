//! The liveness check behind `/healthz`.

use crate::{Error, Pool};

/// Runs `SELECT 1`, proving a connection can be taken and a query answered.
pub async fn ping(pool: &Pool) -> Result<(), Error> {
    sqlx::query_scalar!(r#"SELECT 1 AS "one!: i64""#)
        .fetch_one(pool)
        .await?;
    Ok(())
}
