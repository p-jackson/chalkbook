//! `/` and the root layout. Child modules map to child paths (`healthz` is `/healthz`).

use topcoat::{
    Result,
    context::Cx,
    router::{RouterBuilder, Slot, layout, module_router, page},
    view::{View, view},
};
use ui::document::document;

mod healthz;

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

#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <main>
            <h1>"Chalkbook"</h1>
        </main>
    })
}
