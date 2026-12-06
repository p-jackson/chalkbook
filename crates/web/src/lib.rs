//! Chalkbook's web app: module-routed pages and layouts, shards, procedures,
//! auth and the `chalkbook` CLI. Pages load data and compose `ui` components;
//! they never style anything themselves (ADR 0003).

use domain::{clock::Clock, login::LOGIN_LIFETIME};
use topcoat::{
    asset::{AssetBundle, RouterBuilderAssetExt},
    context::{Cx, context},
    cookie::CookieLayer,
    font::RouterBuilderFontExt as _,
    router::Router,
    runtime::RuntimeLayer,
    session::SessionLifetime,
};

mod app;
mod auth;
pub mod cli;
#[cfg(feature = "test-support")]
mod playground;

/// Builds the app's router around an open, migrated database.
pub fn router(pool: db::Pool, clock: Clock, assets: AssetBundle) -> Router {
    let routes = app::routes()
        .with(pool)
        .with(clock)
        // The cookie's Max-Age. Logins' real expiry is in `db::logins`.
        .with(SessionLifetime(LOGIN_LIFETIME))
        .assets(assets)
        .font(ui::font::GEIST)
        // The most recently added layer runs first: the runtime turns a page
        // rerun into a GET before the cookie layer and the app see it.
        .layer(CookieLayer::new())
        .layer(RuntimeLayer::new());
    #[cfg(feature = "test-support")]
    let routes = routes
        .with(topcoat::session::SessionTokenStore::new(
            auth::token_store::PlainCookieTokenStore,
        ))
        .page(playground::index)
        .page(playground::example_page);
    routes.build()
}

/// The database pool every request shares.
fn pool(cx: &Cx) -> &db::Pool {
    context(cx)
}
