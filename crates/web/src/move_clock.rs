use domain::{clock::Clock, model::Instant};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::not_found, route},
};

use crate::auth;

#[derive(Deserialize)]
struct MoveClockForm {
    now: i64,
}

#[route(POST "/_clock")]
pub(crate) async fn move_clock(
    cx: &Cx,
    Form(form): Form<MoveClockForm>,
) -> Result<(StatusCode, ())> {
    match auth::clock(cx) {
        Clock::Frozen(frozen) => {
            frozen.set(Instant::from_unix_millis(form.now));
            Ok((StatusCode::NO_CONTENT, ()))
        }
        Clock::System => Err(not_found().into()),
    }
}
