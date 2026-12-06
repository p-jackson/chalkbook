use topcoat::{
    Result,
    context::Cx,
    font::link,
    tailwind,
    view::{Child, View, component, view},
};

const APP_NAME: &str = "Chalkbook";

/// The document around a page: `<head>` with the viewport, title, font,
/// stylesheet, Topcoat's runtime script (ADR 0004) and a link to the web app
/// `manifest` if given, and a `<body>` holding `child`.
#[component]
pub async fn document(
    cx: &Cx,
    #[default] manifest: Option<String>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
                <title>(APP_NAME)</title>
                if let Some(manifest) = manifest {
                    <link rel="manifest" href=(manifest)>
                }
                link(font: crate::font::GEIST)
                <link rel="stylesheet" href=(tailwind::stylesheet!())>
                topcoat::runtime::script()
            </head>
            <body class="min-h-dvh antialiased">
                (child)
            </body>
        </html>
    })
}
