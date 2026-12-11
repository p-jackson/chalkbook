use topcoat::{
    Result,
    context::Cx,
    runtime::{Expr, signal},
    view::{Attributes, View, ViewExt as _, attributes, class, component, view},
};

use crate::{
    components::button::{ButtonVariant, button},
    examples::{Example, screen_frame},
};

/// Asks to start a Session once a Set has been filled in before Start. Start
/// posts to `start`, and `dismiss` goes on Not now with `web`'s handler. The
/// Set is saved either way. It shows while `open` is true, over everything
/// else.
#[component]
pub async fn start_prompt(
    cx: &Cx,
    #[into] open: Expr<bool>,
    start: String,
    #[default] dismiss: Attributes,
) -> Result<impl View> {
    Ok(view! {
        <div
            :hidden=$(!open)
            class="fixed inset-0 z-30 flex items-center justify-center bg-foreground/40 p-6"
        >
            <div
                role="alertdialog"
                aria-labelledby="start-prompt-title"
                aria-describedby="start-prompt-description"
                class=(class!(
                    "flex w-full max-w-sm flex-col gap-3 rounded-2xl border border-border bg-card p-5",
                    "text-card-foreground shadow-float",
                ))
            >
                <h2 id="start-prompt-title" class="text-base font-semibold">
                    "Start the Session now?"
                </h2>
                <p id="start-prompt-description" class="text-sm text-muted-foreground">
                    "Your set is saved either way. If you never press Start, Finish uses the time of the first set as the start."
                </p>
                <form method="post" action=(start) class="grid grid-cols-2 gap-2">
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! { type="button" (dismiss) },
                        "Not now"
                    )
                    button(attrs: attributes! { type="submit" }, "Start")
                </form>
            </div>
        </div>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "start-prompt",
    name: "open",
    render: |cx| {
        let open = signal(cx, || true);
        view! { screen_frame(start_prompt(open: $(open.get()), start: "#start".to_owned())) }
            .boxed()
    },
}];
