//! `page_header`: a logged-in page's title, and on tab roots the Account avatar.

use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, class, component, view},
};

use super::AccountLink;
use crate::examples::Example;

/// The page's `<h1>`, with the Account avatar beside it when `account` is
/// given (on tab roots only).
#[component]
pub async fn page_header(
    cx: &Cx,
    #[into] title: String,
    #[default] account: Option<AccountLink>,
) -> Result<impl View> {
    Ok(view! {
        <header class="flex min-h-10 items-center justify-between gap-4">
            <h1 class="min-w-0 text-3xl font-bold tracking-tight">(title)</h1>
            if let Some(account) = account {
                <a
                    href=(account.href)
                    aria-label="Account"
                    class=(class!(
                        "flex size-10 flex-none items-center justify-center rounded-full",
                        "bg-foreground/10 text-base font-semibold text-foreground transition-colors",
                        "outline-none hover:bg-foreground/15 focus-visible:ring-2 focus-visible:ring-ring",
                    ))
                >
                    (initial(&account.email))
                </a>
            }
        </header>
    })
}

/// The letter the avatar shows: the email's first, capitalised.
fn initial(email: &str) -> String {
    email
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map_or_else(String::new, |ch| ch.to_uppercase().collect())
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "page-header",
        name: "tab-root",
        render: |cx| {
            view! {
                page_header(
                    title: "Sessions",
                    account: Some(AccountLink {
                        href: "#account".to_owned(),
                        email: "jo@example.test".to_owned(),
                    }),
                )
            }
            .boxed()
        },
    },
    Example {
        component: "page-header",
        name: "drill-down",
        render: |cx| view! { page_header(title: "Account") }.boxed(),
    },
];

#[cfg(test)]
mod tests {
    use super::initial;

    #[test]
    fn the_initial_is_the_first_letter_capitalised() {
        assert_eq!(initial("jo@example.test"), "J");
        assert_eq!(initial("_ana@example.test"), "A");
        assert_eq!(initial("élodie@example.test"), "É");
        assert_eq!(initial("@"), "");
    }
}
