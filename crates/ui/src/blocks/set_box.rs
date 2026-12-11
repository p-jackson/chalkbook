use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{
        Attributes, Child, StaticClass, View, ViewExt as _, attributes, class, component, view,
    },
};

use crate::{examples::Example, icons};

const BOX: StaticClass = class!(
    "relative flex h-18 min-w-0 touch-manipulation flex-col items-center justify-center gap-0.5",
    "rounded-xl border-2 px-1 pt-3 pb-1 outline-none transition-colors",
    "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2",
    "focus-visible:ring-offset-background",
);

/// What a [`set_box`] shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetBoxText {
    /// The Set's targets, such as `5 @8`, if it has any.
    pub target: Option<String>,
    /// What was done once it's filled in, such as `100×5`, or the Load alone
    /// while it isn't.
    pub done: Option<String>,
    /// The RPE it was done at, such as `@8`.
    pub rpe: Option<String>,
    /// What it records beyond its full reps, such as Mini-sets `+4,4,3` or
    /// Partial Reps `+3p`.
    pub beyond: Option<String>,
    /// Its e1RM as shown, such as `≈185`.
    pub estimate: Option<String>,
}

impl SetBoxText {
    fn detail(&self) -> Option<String> {
        let parts: Vec<&str> = [&self.rpe, &self.beyond, &self.estimate]
            .into_iter()
            .filter_map(Option::as_deref)
            .collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// One Set of a Session Exercise as a box in a [`set_box_grid`]: its number,
/// its target and what was done, or a dash when it has neither. Under what was
/// done is one small line of its RPE, what it did beyond full reps and its
/// e1RM. A filled-in box is tinted and an Extra Set's border is dashed. It's a
/// `<button>`: `attrs` carry its accessible name and what tapping it does.
#[component]
pub async fn set_box(
    cx: &Cx,
    number: usize,
    text: SetBoxText,
    filled_in: bool,
    #[default] extra: bool,
    #[default] attrs: Attributes,
) -> Result<impl View> {
    let detail = text.detail();
    Ok(view! {
        <button
            type="button"
            data-filled-in=(filled_in.then_some("true"))
            class=(class!(
                BOX,
                "border-primary/60 bg-primary/8 active:bg-primary/15" if filled_in,
                "border-border bg-card active:bg-foreground/5" if !filled_in,
                "border-dashed" if extra,
            ))
            (attrs)
        >
            <span class="absolute top-1 left-2 text-xs font-semibold text-muted-foreground">
                (number)
            </span>
            if extra {
                <span class="absolute top-1 right-2 text-xs font-semibold text-muted-foreground uppercase">
                    "Extra"
                </span>
            }
            if let Some(target) = text.target {
                <span class="max-w-full truncate text-xs text-muted-foreground">(target)</span>
            } else if text.done.is_none() {
                <span class="text-xs text-muted-foreground">"–"</span>
            }
            if let Some(done) = text.done {
                <span class=(class!(
                    "max-w-full truncate text-sm font-semibold tabular-nums",
                    "text-muted-foreground" if !filled_in,
                ))>
                    (done)
                </span>
            }
            if let Some(detail) = detail {
                <span class="max-w-full truncate text-xs text-muted-foreground">(detail)</span>
            }
        </button>
    })
}

/// The box after a Session Exercise's [`set_box`]es that adds another. `attrs`
/// carry its `type`, its accessible name and what tapping it does.
#[component]
pub async fn add_set_box(cx: &Cx, #[default] attrs: Attributes) -> Result<impl View> {
    Ok(view! {
        <button
            class=(class!(
                BOX,
                "border-dashed border-border pt-1 text-muted-foreground active:bg-foreground/5",
            ))
            (attrs)
        >
            icon(data: icons::PLUS, attrs: attributes! { class="size-6" })
        </button>
    })
}

/// [`set_box`]es four to a line.
#[component]
pub async fn set_box_grid(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
    Ok(view! {
        <div class="grid grid-cols-4 gap-1.5">(child)</div>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "set-box",
        name: "states",
        render: |cx| {
            view! {
                set_box_grid(
                    set_box(
                        number: 1,
                        text: SetBoxText {
                            target: Some("1–3 @8".to_owned()),
                            done: Some("102.5×3".to_owned()),
                            rpe: Some("@8".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: true,
                        attrs: attributes! { aria-label="Set 1" },
                    )
                    set_box(
                        number: 2,
                        text: SetBoxText {
                            done: Some("100".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: false,
                        attrs: attributes! { aria-label="Set 2" },
                    )
                    set_box(
                        number: 3,
                        text: SetBoxText::default(),
                        filled_in: false,
                        attrs: attributes! { aria-label="Set 3" },
                    )
                    set_box(
                        number: 4,
                        text: SetBoxText {
                            target: Some("4–6 @8".to_owned()),
                            done: Some("90×0".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: true,
                        extra: true,
                        attrs: attributes! { aria-label="Set 4" },
                    )
                    add_set_box(attrs: attributes! { type="button" aria-label="Add a set" })
                )
            }
            .boxed()
        },
    },
    Example {
        component: "set-box",
        name: "set-types",
        render: |cx| {
            view! {
                set_box_grid(
                    set_box(
                        number: 1,
                        text: SetBoxText {
                            target: Some("1–3 @8".to_owned()),
                            done: Some("150×3".to_owned()),
                            rpe: Some("@9".to_owned()),
                            estimate: Some("≈172".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: true,
                        attrs: attributes! { aria-label="Set 1" },
                    )
                    set_box(
                        number: 2,
                        text: SetBoxText {
                            target: Some("Backoff 4–6 @8 · 85%".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: false,
                        attrs: attributes! { aria-label="Set 2" },
                    )
                    set_box(
                        number: 3,
                        text: SetBoxText {
                            target: Some("Myo-rep 12–15 @9 + 4 × 5".to_owned()),
                            done: Some("60×14".to_owned()),
                            rpe: Some("@9".to_owned()),
                            beyond: Some("+5,4,4".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: true,
                        attrs: attributes! { aria-label="Set 3" },
                    )
                    set_box(
                        number: 4,
                        text: SetBoxText {
                            target: Some("To Failure 10–15".to_owned()),
                            done: Some("40×12".to_owned()),
                            beyond: Some("+3p".to_owned()),
                            ..SetBoxText::default()
                        },
                        filled_in: true,
                        attrs: attributes! { aria-label="Set 4" },
                    )
                )
            }
            .boxed()
        },
    },
];
