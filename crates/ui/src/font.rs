//! Geist, the theme's font, served by the app itself.
//!
//! The iPhone's system font doesn't exist in the Linux container that makes the
//! visual baselines, so the app brings its own (ADR 0005). The file is pinned
//! to a Fontsource release, downloaded when the asset bundle is built and served
//! from the bundle, never from a CDN at runtime.

use topcoat::{
    asset::asset,
    font::{Font, font},
};

/// Geist's variable weights, Latin subset. Licensed OFL-1.1.
pub const GEIST: Font = font! {
    "Geist",
    @font-face {
        src: url(asset!(
            "https://cdn.jsdelivr.net/npm/@fontsource-variable/geist@5.3.0/files/geist-latin-wght-normal.woff2"
        )) format("woff2") tech("variations");
        font-weight: 100 900;
        font-style: normal;
        font-display: swap;
    }
};
