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

pub(crate) fn routes() -> RouterBuilder {
    module_router!()
}

#[layout]
async fn root_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    Ok(view! {
        document((slot))
    })
}
