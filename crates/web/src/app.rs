use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, RouterBuilder, Slot, href, layout, module_router,
        response::{IntoResponse, Response},
        route,
    },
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
        document(manifest: Some(href!(manifest).resolve(cx)), (slot))
    })
}

/// `/manifest.webmanifest`: makes the whole site one web app when it's added
/// to the Home Screen. Without it, iOS scopes the app to the page it was added
/// from, and opens every other page in Safari's in-app browser. Served to
/// logged-out requests too, since browsers fetch it without cookies.
#[route(GET "./manifest.webmanifest")]
async fn manifest(cx: &Cx) -> Result<WebManifest> {
    let home = href!(_logged_in::home).resolve(cx);
    Ok(WebManifest(serde_json::json!({
        "name": "Chalkbook",
        "short_name": "Chalkbook",
        "id": home,
        "start_url": home,
        "scope": home,
        "display": "standalone",
    })))
}

/// A web app manifest, served as `application/manifest+json`.
struct WebManifest(serde_json::Value);

impl IntoResponse for WebManifest {
    fn into_response(self, _cx: &Cx) -> Result<Response> {
        Ok(Response::builder()
            .header("Content-Type", "application/manifest+json")
            .body(Body::from(self.0.to_string()))?)
    }
}
