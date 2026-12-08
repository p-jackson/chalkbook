use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{RouterErrorExt as _, SeeOther, see_other},
        route,
    },
};

use super::{planned_exercise_href, requested_planned_exercise};
use crate::{auth::require_user, pool};

pub(crate) mod planned_set_id;

#[route(POST)]
pub(crate) async fn add_set(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let added = db::planned_sets::add_like_last(&mut tx, user, planned.id).await?;
    tx.commit().await?;
    added.ok_or_not_found()?;
    Ok(see_other(planned_exercise_href(cx, workout.id, planned.id)))
}
