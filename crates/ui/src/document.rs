use topcoat::{
    Result,
    context::Cx,
    font::link,
    runtime::expr,
    tailwind,
    view::{Child, Unescaped, View, component, view},
};

const APP_NAME: &str = "Chalkbook";

const WAKE_ON_SHOW_SCRIPT: &str = r#"(() => {
  const wake = () => fetch("/wake", { cache: "no-store" }).catch(() => {});
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") wake();
  });
  window.addEventListener("pageshow", wake);
})();"#;

/// The name of the cookie holding the browser's offset from UTC in minutes,
/// which the [`document`] writes on every page load (ADR 0008).
pub const UTC_OFFSET_COOKIE: &str = "utc_offset";

/// The document around a page: `<head>` with the viewport, title, icons, font,
/// stylesheet, Topcoat's runtime script (ADR 0004), the wake script and a link
/// to the web app `manifest` if given, and a `<body>` holding `child`. Each load
/// writes the browser's offset from UTC to the [`UTC_OFFSET_COOKIE`] and to the
/// body's `data-utc-offset`.
#[component]
pub async fn document(
    cx: &Cx,
    #[default] manifest: Option<String>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let utc_offset = expr!(raw!(
        "(() => { const minutes = -new Date().getTimezoneOffset(); document.cookie = 'utc_offset=' + minutes + '; path=/; max-age=31536000; samesite=lax'; return String(minutes); })()",
        String::new()
    ))
    .dynamic();
    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
                <title>(APP_NAME)</title>
                <link rel="icon" type="image/png" sizes="32x32" href=(crate::app_icon::FAVICON)>
                <link rel="apple-touch-icon" href=(crate::app_icon::APPLE_TOUCH_ICON)>
                if let Some(manifest) = manifest {
                    <link rel="manifest" href=(manifest)>
                }
                link(font: crate::font::GEIST)
                <link rel="stylesheet" href=(tailwind::stylesheet!())>
                topcoat::runtime::script()
                <script>(Unescaped::new_unchecked(WAKE_ON_SHOW_SCRIPT))</script>
            </head>
            <body class="min-h-dvh antialiased" :data-utc-offset=(utc_offset)>
                (child)
            </body>
        </html>
    })
}
