use domain::{
    model::{SessionId, SetId},
    session::SessionExercise,
};
use topcoat::{context::Cx, router::href};

use super::session_id;

pub(crate) mod set_id;

pub(crate) fn set_title(exercise: &SessionExercise, index: usize) -> String {
    format!("{} · Set {}", exercise.name, index + 1)
}

pub(crate) fn set_href(cx: &Cx, session: SessionId, set: SetId) -> String {
    href!(set_id::set_page, session_id: session.get(), set_id: set.get()).resolve(cx)
}
