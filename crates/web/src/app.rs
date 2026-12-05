//! The root layout. Child modules map to child paths (`healthz` is `/healthz`),
//! and `_logged_in` is a group: its pages need a Login and sit at the paths of
//! its own children, starting with `/`.

use topcoat::{
    Result,
    context::Cx,
    router::{RouterBuilder, Slot, layout, module_router},
    view::{View, view},
};
use ui::document::document;

pub(crate) mod _logged_in;
mod healthz;
pub(crate) mod login;
pub(crate) mod logout;
pub(crate) mod signup;

/// Every handler in this module tree.
pub(crate) fn routes() -> RouterBuilder {
    module_router!()
}

#[layout]
async fn root_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    Ok(view! {
        document((slot))
    })
}
