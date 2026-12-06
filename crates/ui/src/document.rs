use topcoat::{
    Result,
    context::Cx,
    font::link,
    tailwind,
    view::{Child, Unescaped, View, component, view},
};

const APP_NAME: &str = "Chalkbook";

/// Fetches `/wake` whenever the tab is shown (unlocking the phone, switching
/// back to the tab, a back-forward cache restore), so a suspended Machine is
/// already resuming by the time anything is tapped (ADR 0007).
///
/// The only hand-written script in Chalkbook. Topcoat's runtime binds `@event`
/// handlers to elements only, and `visibilitychange` fires on `document` and
/// `pageshow` on `window`, so neither can be reached the runtime's way (ADR 0004).
/// It lives here in `ui` with the shell, which renders it on every page; the
/// runtime keeps it across client-side navigations because every page's shell
/// has the same script.
const WAKE_SCRIPT: &str = r#"(() => {
  const wake = () => fetch("/wake", { cache: "no-store" }).catch(() => {});
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") wake();
  });
  window.addEventListener("pageshow", wake);
})();"#;

/// The document around a page: `<head>` with the viewport, title, font,
/// stylesheet, Topcoat's runtime script (ADR 0004), the wake script and a link
/// to the web app `manifest` if given, and a `<body>` holding `child`.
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
                <script>(Unescaped::new_unchecked(WAKE_SCRIPT))</script>
            </head>
            <body class="min-h-dvh antialiased">
                (child)
            </body>
        </html>
    })
}
