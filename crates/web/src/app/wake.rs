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
