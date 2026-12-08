#![expect(
    unreachable_pub,
    reason = "Topcoat's #[component] moves each `pub async fn` inside a trait impl, where its \
              `pub` is unreachable; the component itself is exported through a generated struct"
)]

use domain as _;

/// The app's icon: five chalk tally marks that are also a loaded barbell, from
/// App icon for the Home Screen and browser tab (#53). The PNGs are exported
/// from the drawing on the `prototype/app-icon` branch.
pub mod app_icon;
/// App composites built from the components: what `web`'s pages are made of.
pub mod blocks;
/// Topcoat UI components, copied in with `topcoat ui add` and edited to suit.
/// `components.toml` records what was installed, and each module's docs say
/// what changed from the registry's copy, if anything did beyond lint
/// attributes.
pub mod components;
/// The `<html>` shell every page renders inside.
pub mod document;
/// Every component's named examples: its props filled in from literals, so it
/// can be seen and tested in isolation. `web` renders them at `/_playground`
/// when built with `test-support`, and the `@visual` Playwright tests take a
/// baseline of each one. A new component adds an `EXAMPLES` list next to it
/// and chains it into [`examples::all`].
pub mod examples;
/// Geist, the theme's font, served by the app itself. The iPhone's system font
/// doesn't exist in the Linux container that makes the visual baselines, so the
/// app brings its own. The file is pinned to a Fontsource release, downloaded
/// when the asset bundle is built and served from the bundle, never from a CDN
/// at runtime.
pub mod font;
/// The app's icons: Lucide outlines (ISC licence), copied in by hand so the
/// build downloads nothing.
pub mod icons;
/// Layout primitives. Pages in `web` arrange their content with these and never
/// with classes, so every spacing and alignment choice is a variant here.
pub mod layout;
/// The logged-in app's navigation shell, from Prototype: app shell and
/// navigation (#21), variant D: a page header, and floating at the bottom a
/// tab bar with, on drill-down pages, a back button beside it. `web` decides
/// which tab a page belongs to and where its links go.
pub mod shell;
/// Text that isn't a heading or a control: notes and links within them.
pub mod text;
