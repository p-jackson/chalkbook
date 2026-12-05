//! Runs Tailwind over `src/**` with `styles.css` (the theme) as its input.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    topcoat::tailwind::BuildConfig::new()
        .input("styles.css")
        .render()?;
    Ok(())
}
