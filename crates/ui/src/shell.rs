/// The frame of every logged-in page.
pub mod app_shell;
/// The round up-link beside the tab bar on drill-down pages.
pub mod back_button;
/// A logged-in page's title, and on tab roots the Account avatar.
pub mod page_header;
/// The four tabs, with the current one marked.
pub mod tab_bar;
/// The way back to an unfinished Session from anywhere else.
pub mod unfinished_bar;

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

/// The user's unfinished Session, shown above the tab bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfinishedSession {
    /// The Session's page.
    pub href: String,
    pub name: String,
    /// How it's going, such as `0:42 · 3/5 sets` or `Not started`.
    pub progress: String,
}

fn example_links() -> TabLinks {
    TabLinks {
        today: "#today".to_owned(),
        sessions: "#sessions".to_owned(),
        workouts: "#workouts".to_owned(),
        progress: "#progress".to_owned(),
    }
}

pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    tab_bar::EXAMPLES
        .iter()
        .chain(back_button::EXAMPLES)
        .chain(page_header::EXAMPLES)
        .chain(app_shell::EXAMPLES)
        .chain(unfinished_bar::EXAMPLES)
}
