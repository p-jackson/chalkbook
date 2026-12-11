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
mod exercise_picker;
mod local_time;
#[cfg(feature = "test-support")]
mod move_clock;
mod name_error;
#[cfg(feature = "test-support")]
mod playground;
mod pre_migrate;
mod purge;
mod shell;

/// Builds the app's router around an open, migrated database.
pub fn router(pool: db::Pool, clock: Clock, assets: AssetBundle) -> Router {
    let routes = app::routes()
        .with(pool)
        .with(clock)
        .with(auth::LoginLimiter::default())
        .with(SessionLifetime(LOGIN_LIFETIME))
        .assets(assets)
        .font(ui::font::GEIST)
        .route(app::_logged_in::sessions::session_id::session_overview)
        .route(app::_logged_in::sessions::session_id::save_set)
        .route(app::_logged_in::sessions::session_id::change_set_type)
        .route(app::_logged_in::sessions::session_id::add_session_set)
        .layer(CookieLayer::new())
        .layer(RuntimeLayer::new());
    #[cfg(feature = "test-support")]
    let routes = routes
        .with(topcoat::session::SessionTokenStore::new(
            auth::token_store::PlainCookieTokenStore,
        ))
        .route(move_clock::move_clock)
        .page(playground::index)
        .page(playground::example_page);
    routes.build()
}

fn pool(cx: &Cx) -> &db::Pool {
    context(cx)
}
