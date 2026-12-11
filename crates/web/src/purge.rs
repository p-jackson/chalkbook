use std::time::Duration;

use domain::{clock::Clock, session};

const EVERY: Duration = Duration::from_hours(24);

pub(crate) async fn every_day(pool: db::Pool, clock: Clock) {
    let mut interval = tokio::time::interval(EVERY);
    loop {
        interval.tick().await;
        match purge_once(&pool, &clock).await {
            Ok(0) => {}
            Ok(purged) => tracing::info!("purged {purged} Sessions deleted over 30 days ago"),
            Err(error) => tracing::error!("couldn't purge deleted Sessions: {error}"),
        }
    }
}

async fn purge_once(pool: &db::Pool, clock: &Clock) -> Result<u64, db::Error> {
    let mut tx = db::write_tx(pool).await?;
    let purged = db::sessions::purge(&mut tx, session::purge_cutoff(clock.now())).await?;
    tx.commit().await?;
    Ok(purged)
}
