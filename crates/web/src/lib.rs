//! Chalkbook's web app: module-routed pages and layouts, shards, procedures,
//! auth and the `chalkbook` CLI. Pages load data and compose `ui` components;
//! they never style anything themselves (ADR 0003).

use domain::clock::Clock;
use topcoat::{
    asset::{AssetBundle, RouterBuilderAssetExt},
    context::{Cx, context},
    font::RouterBuilderFontExt as _,
    router::Router,
    runtime::RuntimeLayer,
};

// `test-support` turns on fixtures; nothing loads one yet.
#[cfg(feature = "test-support")]
use fixtures as _;

mod app;
pub mod cli;
#[cfg(feature = "test-support")]
mod playground;

/// Builds the app's router around an open, migrated database.
pub fn router(pool: db::Pool, clock: Clock, assets: AssetBundle) -> Router {
    let routes = app::routes()
        .with(pool)
        .with(clock)
        .assets(assets)
        .font(ui::font::GEIST)
        // Topcoat's runtime (ADR 0004), which the document shell loads.
        .layer(RuntimeLayer::new());
    #[cfg(feature = "test-support")]
    let routes = routes
        .page(playground::index)
        .page(playground::example_page);
    routes.build()
}

/// The database pool every request shares.
fn pool(cx: &Cx) -> &db::Pool {
    context(cx)
}
