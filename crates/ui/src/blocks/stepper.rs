use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{StaticClass, View, ViewExt as _, attributes, class, component, view},
};

use crate::{examples::Example, icons, layout::columns::columns};

const STEP: StaticClass = class!(
    "flex size-11 flex-none touch-manipulation items-center justify-center rounded-lg",
    "bg-foreground/5 text-foreground transition-colors outline-none",
    "hover:bg-foreground/10 active:bg-foreground/15 focus-visible:ring-2 focus-visible:ring-ring",
    "disabled:pointer-events-none disabled:opacity-40",
);

/// Which of a [`stepper`]'s buttons would change its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanStep {
    pub down: bool,
    pub up: bool,
}

/// An optional number between − and + buttons, with Clear when it has a value.
/// It's a form: each button posts `step` (`down`, `up` or `clear`) and `field`
/// to `action`. It sends steps, not values, so a press made before the page has
/// caught up still counts.
#[component]
pub async fn stepper(
    cx: &Cx,
    #[into] label: String,
    value: Option<String>,
    can_step: CanStep,
    #[into] action: String,
    #[into] field: String,
) -> Result<impl View> {
    let clear = format!("Clear {label}");
    let decrease = format!("Decrease {label}");
    let increase = format!("Increase {label}");
    let empty = value.is_none();
    Ok(view! {
        <form
            method="post"
            action=(action)
            role="group"
            aria-label=(&label)
            class="flex min-w-0 flex-col gap-1 rounded-xl border border-border bg-card p-2 text-card-foreground"
        >
            <input type="hidden" name="field" value=(field)>
            <div class="flex h-6 items-center justify-between gap-2 pl-1">
                <span class="text-sm text-muted-foreground">(&label)</span>
                if !empty {
                    <button
                        type="submit"
                        name="step"
                        value="clear"
                        aria-label=(clear)
                        class="-my-2 flex h-10 items-center rounded-md px-1 text-sm text-muted-foreground underline underline-offset-4 outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    >
                        "Clear"
                    </button>
                }
            </div>
            <div class="flex items-center justify-between gap-1">
                <button
                    type="submit"
                    name="step"
                    value="down"
                    aria-label=(decrease)
                    disabled=(!can_step.down)
                    class=(STEP)
                >
                    icon(data: icons::MINUS, attrs: attributes! { class="size-5" })
                </button>
                <output
                    class=(class!(
                        "min-w-0 flex-1 text-center text-lg font-semibold tabular-nums",
                        "text-muted-foreground" if empty,
                    ))
                >
                    (value.unwrap_or_else(|| "–".to_owned()))
                </output>
                <button
                    type="submit"
                    name="step"
                    value="up"
                    aria-label=(increase)
                    disabled=(!can_step.up)
                    class=(STEP)
                >
                    icon(data: icons::PLUS, attrs: attributes! { class="size-5" })
                </button>
            </div>
        </form>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "stepper",
        name: "default",
        render: |cx| {
            view! {
                stepper(
                    label: "Percent",
                    value: Some("85%".to_owned()),
                    can_step: CanStep { down: true, up: true },
                    action: "#step",
                    field: "percent",
                )
            }
            .boxed()
        },
    },
    Example {
        component: "stepper",
        name: "in-columns",
        render: |cx| {
            view! {
                columns(
                    stepper(
                        label: "From",
                        value: Some("12".to_owned()),
                        can_step: CanStep { down: true, up: true },
                        action: "#step",
                        field: "from",
                    )
                    stepper(
                        label: "To",
                        value: None,
                        can_step: CanStep { down: false, up: true },
                        action: "#step",
                        field: "to",
                    )
                    stepper(
                        label: "Percent",
                        value: Some("100%".to_owned()),
                        can_step: CanStep { down: true, up: false },
                        action: "#step",
                        field: "percent",
                    )
                )
            }
            .boxed()
        },
    },
];
