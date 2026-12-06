//! Chalkbook's presentational components: the only crate with styling (ADR 0003).
//!
//! Components get everything through props and never touch the database. From
//! `domain` they may use only `domain::model`.

#![expect(
    unreachable_pub,
    reason = "Topcoat's #[component] moves each `pub async fn` inside a trait impl, where its \
              `pub` is unreachable; the component itself is exported through a generated struct"
)]

// The dependency edge from the crate conventions (#12): ui may use domain::model.
// Nothing does yet.
use domain as _;

pub mod blocks;
pub mod components;
pub mod document;
pub mod examples;
pub mod font;
pub mod layout;
pub mod text;
