/// Children in two columns of equal width.
pub mod columns;
/// Children side by side.
pub mod row;
/// The frame of a whole page.
pub mod screen;
/// A titled group of content within a screen.
pub mod section;
/// Children one above the other.
pub mod stack;

use crate::examples::Example;

/// The space between the children of a [`stack`](stack::stack) or [`row`](row::row).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gap {
    None,
    /// 4px.
    Xs,
    /// 8px.
    Sm,
    /// 16px.
    #[default]
    Md,
    /// 24px.
    Lg,
    /// 32px.
    Xl,
}

impl Gap {
    fn class(self) -> &'static str {
        match self {
            Self::None => "gap-0",
            Self::Xs => "gap-1",
            Self::Sm => "gap-2",
            Self::Md => "gap-4",
            Self::Lg => "gap-6",
            Self::Xl => "gap-8",
        }
    }
}

/// Where children sit across a [`stack`](stack::stack) or [`row`](row::row): horizontally in a stack,
/// vertically in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    /// Fill the cross axis.
    Stretch,
}

impl Align {
    fn class(self) -> &'static str {
        match self {
            Self::Start => "items-start",
            Self::Center => "items-center",
            Self::End => "items-end",
            Self::Stretch => "items-stretch",
        }
    }
}

pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    screen::EXAMPLES
        .iter()
        .chain(stack::EXAMPLES)
        .chain(row::EXAMPLES)
        .chain(columns::EXAMPLES)
        .chain(section::EXAMPLES)
}
