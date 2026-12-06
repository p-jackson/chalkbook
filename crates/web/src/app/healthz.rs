use topcoat::{Result, context::Cx, router::route};

use crate::pool;

#[route(GET)]
async fn healthz(cx: &Cx) -> Result<&'static str> {
    db::health::ping(pool(cx)).await?;
    Ok("ok")
}
