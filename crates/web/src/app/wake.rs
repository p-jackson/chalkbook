//! `/wake`: what the document shell fetches when the tab becomes visible, so a
//! suspended Machine resumes before the next real request (ADR 0007). It needs
//! no Login, never reads the database or the session, and so never extends a
//! Login or sets a cookie.

use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, header, route},
};

#[route(GET)]
async fn wake(cx: &Cx) -> Result<(StatusCode, [(header::HeaderName, &'static str); 1], ())> {
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
        (),
    ))
}
