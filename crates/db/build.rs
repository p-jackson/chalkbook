//! `sqlx::migrate!` embeds `migrations/` at compile time, but Cargo doesn't know
//! that, so a new or changed migration has to trigger a rebuild explicitly.

fn main() {
    println!("cargo::rerun-if-changed=migrations");
}
