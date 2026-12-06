//! `/logout`: a POST that ends this browser's Login.

use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, see_other},
        href, route,
    },
};

use crate::{app::login, auth};

#[route(POST)]
pub(crate) async fn log_out(cx: &Cx) -> Result<SeeOther> {
    auth::log_out(cx).await?;
    Ok(see_other(href!(login::login_page).resolve(cx)))
}
