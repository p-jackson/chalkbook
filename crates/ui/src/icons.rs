use topcoat::{icon::IconData, view::svg::ViewBox};

macro_rules! outline {
    ($($path:literal),+ $(,)?) => {
        IconData::unescaped_unchecked(
            ViewBox::new(0.0, 0.0, 24.0, 24.0),
            concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $($path,)+
                "</g>",
            ),
        )
    };
}

/// Lucide `sun`: the Today tab.
pub const SUN: IconData = outline!(
    r#"<circle cx="12" cy="12" r="4"/>"#,
    r#"<path d="M12 2v2"/><path d="M12 20v2"/>"#,
    r#"<path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/>"#,
    r#"<path d="M2 12h2"/><path d="M20 12h2"/>"#,
    r#"<path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#,
);

/// Lucide `history`: the Sessions tab.
pub const HISTORY: IconData = outline!(
    r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/>"#,
    r#"<path d="M3 3v5h5"/>"#,
    r#"<path d="M12 7v5l4 2"/>"#,
);

/// Lucide `clipboard-list`: the Workouts tab.
pub const CLIPBOARD_LIST: IconData = outline!(
    r#"<rect width="8" height="4" x="8" y="2" rx="1" ry="1"/>"#,
    r#"<path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>"#,
    r#"<path d="M12 11h4"/><path d="M12 16h4"/>"#,
    r#"<path d="M8 11h.01"/><path d="M8 16h.01"/>"#,
);

/// Lucide `trending-up`: the Progress tab.
pub const TRENDING_UP: IconData = outline!(
    r#"<path d="M16 7h6v6"/>"#,
    r#"<path d="m22 7-8.5 8.5-5-5L2 17"/>"#,
);

/// Lucide `chevron-left`: the back button.
pub const CHEVRON_LEFT: IconData = outline!(r#"<path d="m15 18-6-6 6-6"/>"#);

/// Lucide `chevron-right`: a list row that opens something.
pub const CHEVRON_RIGHT: IconData = outline!(r#"<path d="m9 18 6-6-6-6"/>"#);

/// Lucide `plus`: a list row that adds something.
pub const PLUS: IconData = outline!(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);

/// Lucide `minus`: taking one away.
pub const MINUS: IconData = outline!(r#"<path d="M5 12h14"/>"#);

/// Lucide `chevron-up`: moving a list row up.
pub const CHEVRON_UP: IconData = outline!(r#"<path d="m18 15-6-6-6 6"/>"#);

/// Lucide `chevron-down`: moving a list row down.
pub const CHEVRON_DOWN: IconData = outline!(r#"<path d="m6 9 6 6 6-6"/>"#);

/// Lucide `check`: the current choice.
pub const CHECK: IconData = outline!(r#"<path d="M20 6 9 17l-5-5"/>"#);
