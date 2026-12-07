use topcoat::asset::{Asset, asset};

/// The browser tab's icon, 32×32: the mark redrawn flat on a 16px grid, since
/// the chalk drawing blurs at that size.
pub const FAVICON: Asset = asset!("assets/favicon.png");

/// The iPhone Home Screen's icon, 180×180 and opaque.
pub const APPLE_TOUCH_ICON: Asset = asset!("assets/apple-touch-icon.png");

/// One PNG for the web app manifest's `icons`.
pub struct ManifestIcon {
    /// The PNG.
    pub image: Asset,
    /// The manifest's `sizes`: its width and height in pixels.
    pub sizes: &'static str,
    /// The manifest's `purpose`.
    pub purpose: &'static str,
}

/// Every icon the web app manifest lists. The `maskable` one is drawn smaller,
/// so it survives being cropped to a circle.
pub const MANIFEST_ICONS: [ManifestIcon; 3] = [
    ManifestIcon {
        image: asset!("assets/icon-192.png"),
        sizes: "192x192",
        purpose: "any",
    },
    ManifestIcon {
        image: asset!("assets/icon-512.png"),
        sizes: "512x512",
        purpose: "any",
    },
    ManifestIcon {
        image: asset!("assets/icon-maskable-512.png"),
        sizes: "512x512",
        purpose: "maskable",
    },
];
