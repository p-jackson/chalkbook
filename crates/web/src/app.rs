use topcoat::{
    Result,
    asset::asset_config,
    context::Cx,
    router::{
        Body, RouterBuilder, Slot, href, layout, module_router,
        response::{IntoResponse, Response},
        route,
    },
    view::{View, view},
};
use ui::{app_icon::MANIFEST_ICONS, document::document};

pub(crate) mod _logged_in;
mod healthz;
pub(crate) mod login;
pub(crate) mod logout;
pub(crate) mod signup;
mod wake;

pub(crate) fn routes() -> RouterBuilder {
    module_router!()
}

#[layout]
async fn root_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    Ok(view! {
        document(manifest: Some(href!(manifest).resolve(cx)), (slot))
    })
}

#[route(GET "./manifest.webmanifest")]
async fn manifest(cx: &Cx) -> Result<WebManifest> {
    let home = href!(_logged_in::home).resolve(cx);
    let icons = MANIFEST_ICONS.map(|icon| {
        serde_json::json!({
            "src": asset_config(cx).resolve(cx, icon.image),
            "sizes": icon.sizes,
            "type": "image/png",
            "purpose": icon.purpose,
        })
    });
    Ok(WebManifest(serde_json::json!({
        "name": "Chalkbook",
        "short_name": "Chalkbook",
        "id": home,
        "start_url": home,
        "scope": home,
        "display": "standalone",
        "icons": icons,
    })))
}

struct WebManifest(serde_json::Value);

impl IntoResponse for WebManifest {
    fn into_response(self, _cx: &Cx) -> Result<Response> {
        Ok(Response::builder()
            .header("Content-Type", "application/manifest+json")
            .body(Body::from(self.0.to_string()))?)
    }
}
