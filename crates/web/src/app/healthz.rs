//! `/healthz`: 200 when the database answers, 500 when it doesn't.

use topcoat::{Result, context::Cx, router::route};

use crate::pool;

#[route(GET)]
async fn healthz(cx: &Cx) -> Result<&'static str> {
    db::health::ping(pool(cx)).await?;
    Ok("ok")
}
