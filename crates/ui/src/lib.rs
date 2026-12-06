#![expect(
    unreachable_pub,
    reason = "Topcoat's #[component] moves each `pub async fn` inside a trait impl, where its \
              `pub` is unreachable; the component itself is exported through a generated struct"
)]

use domain as _;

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
/// Layout primitives. Pages in `web` arrange their content with these and never
/// with classes, so every spacing and alignment choice is a variant here.
pub mod layout;
/// Text that isn't a heading or a control: notes and links within them.
pub mod text;
