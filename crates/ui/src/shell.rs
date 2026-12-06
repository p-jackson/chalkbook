//! The logged-in app's navigation shell, from Prototype: app shell and
//! navigation (#21), variant D: a page header, and floating at the bottom a
//! tab bar with, on drill-down pages, a back button beside it.
//!
//! `web` decides which tab a page belongs to and where its links go, and
//! passes them in; nothing here knows the app's routes.

pub mod app_shell;
pub mod back_button;
pub mod page_header;
pub mod tab_bar;

use topcoat::icon::IconData;

use crate::{examples::Example, icons};

/// One of the tab bar's four destinations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Today,
    Sessions,
    Workouts,
    Progress,
}

impl Tab {
    /// Every tab, in the bar's order.
    pub const ALL: [Self; 4] = [Self::Today, Self::Sessions, Self::Workouts, Self::Progress];

    /// The tab's name, shown under its icon.
    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Sessions => "Sessions",
            Self::Workouts => "Workouts",
            Self::Progress => "Progress",
        }
    }

    fn icon(self) -> IconData {
        match self {
            Self::Today => icons::SUN,
            Self::Sessions => icons::HISTORY,
            Self::Workouts => icons::CLIPBOARD_LIST,
            Self::Progress => icons::TRENDING_UP,
        }
    }
}

/// Where each tab links to: its root page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabLinks {
    pub today: String,
    pub sessions: String,
    pub workouts: String,
    pub progress: String,
}

impl TabLinks {
    /// The link for `tab`.
    pub fn href(&self, tab: Tab) -> &str {
        match tab {
            Tab::Today => &self.today,
            Tab::Sessions => &self.sessions,
            Tab::Workouts => &self.workouts,
            Tab::Progress => &self.progress,
        }
    }
}

/// Where a drill-down page's back button goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackLink {
    pub href: String,
    /// What a screen reader announces, such as "Back to Today". The button
    /// itself shows only an arrow.
    pub label: String,
}

/// The Account page's link from a tab root's header, shown as the logged-in
/// user's initial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountLink {
    pub href: String,
    /// The logged-in user's email; the avatar shows its first letter.
    pub email: String,
}

/// Links to nowhere, for examples.
fn example_links() -> TabLinks {
    TabLinks {
        today: "#today".to_owned(),
        sessions: "#sessions".to_owned(),
        workouts: "#workouts".to_owned(),
        progress: "#progress".to_owned(),
    }
}

/// Every shell component's named examples, for `/_playground`.
pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    tab_bar::EXAMPLES
        .iter()
        .chain(back_button::EXAMPLES)
        .chain(page_header::EXAMPLES)
        .chain(app_shell::EXAMPLES)
}
