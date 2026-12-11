use topcoat::{
    Result,
    context::Cx,
    runtime::{Event, Expr, Signal, expr, record, signal},
    view::{
        Attributes, Child, StaticClass, View, ViewExt as _, attributes, class, component, view,
    },
};

use crate::{
    components::button::{ButtonSize, ButtonVariant, button},
    examples::{Example, screen_frame},
};

/// The value of a [`SetSheet`] the keypad types into, as
/// [`SetSheet::field`] holds it.
pub mod field {
    /// The Load, in kg.
    pub const LOAD: i64 = 0;
    pub const REPS: i64 = 1;
    /// The RPE, picked from a grid instead of typed.
    pub const RPE: i64 = 2;
}

/// A Set being entered in the [`set_sheet`]: which Set it is, and the draft of
/// what was done, held in the browser until it's saved. `web` makes one per
/// page, fills it when a set box is tapped, and sends the draft when Save is
/// pressed. Missing values are numbers the browser can do arithmetic on: no
/// Load is 0 grams, no reps is -1 and no RPE is 0.
#[record]
#[derive(Clone)]
pub struct SetSheet {
    pub open: Signal<bool>,
    /// The Set's id.
    pub set: Signal<i64>,
    /// The Exercise's name.
    pub exercise: Signal<String>,
    /// Its place in the Session Exercise, from 1.
    pub number: Signal<i64>,
    pub extra: Signal<bool>,
    /// Its targets as text, or empty if it has none.
    pub target: Signal<String>,
    /// What ± changes the Load by, in grams: the Exercise's Load Step, or 500
    /// if it has none.
    pub load_step: Signal<i64>,
    /// The Load in grams. 0 is none.
    pub load: Signal<i64>,
    /// How many of the Load's decimals show: -1 for none and no point, 0 for
    /// a point just typed, then 1 or 2. [`load_decimals`] gives it for a Load.
    pub load_decimals: Signal<i64>,
    /// -1 is none, and 0 is a missed attempt.
    pub reps: Signal<i64>,
    /// In tenths. 0 is none.
    pub rpe: Signal<i64>,
    /// The [`field`] being entered.
    pub field: Signal<i64>,
    /// Whether the next digit replaces the field's value instead of adding to
    /// it, as after moving to a field or pressing ±.
    pub fresh: Signal<bool>,
}

/// What the [`set_sheet`] opens with for one Set: which it is and what was
/// done so far, held the way [`SetSheet`] holds them.
#[record]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetDraft {
    pub set: i64,
    pub exercise: String,
    pub number: i64,
    pub extra: bool,
    pub target: String,
    pub load_step: i64,
    pub load: i64,
    pub load_decimals: i64,
    pub reps: i64,
    pub rpe: i64,
}

/// What saving a [`SetSheet`] tells the page.
#[record]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// The Set was filled in before the Session was started, so the page asks
    /// to start it.
    pub ask_to_start: bool,
    /// The Set whose box comes next, if any, for Save · next set.
    pub next: Option<SetDraft>,
}

impl SetSheet {
    /// A closed sheet.
    pub fn new(cx: &Cx) -> Self {
        Self {
            open: signal(cx, || false),
            set: signal(cx, || 0i64),
            exercise: signal(cx, String::new),
            number: signal(cx, || 0i64),
            extra: signal(cx, || false),
            target: signal(cx, String::new),
            load_step: signal(cx, || 500i64),
            load: signal(cx, || 0i64),
            load_decimals: signal(cx, || -1i64),
            reps: signal(cx, || -1i64),
            rpe: signal(cx, || 0i64),
            field: signal(cx, || field::LOAD),
            fresh: signal(cx, || true),
        }
    }
}

/// How many decimals a Load of `grams` shows in a [`SetSheet`].
pub fn load_decimals(grams: i64) -> i64 {
    if grams % 1000 == 0 {
        -1
    } else if grams % 100 == 0 {
        1
    } else {
        2
    }
}

const KEY: StaticClass = class!(
    "flex h-12 touch-manipulation items-center justify-center rounded-xl text-xl font-medium",
    "outline-none select-none focus-visible:ring-2 focus-visible:ring-ring",
    "disabled:pointer-events-none disabled:opacity-25",
);

const PLAIN_KEY: StaticClass = class!("bg-foreground/5 active:bg-foreground/15");

const FUNCTION_KEY: StaticClass = class!("bg-foreground/10 text-base active:bg-foreground/20");

/// The bottom sheet for entering one Set, from Prototype: logging a Session on
/// iPhone (#11), variant C. It shows the exercise and set number, the target,
/// and the Load, reps and RPE. Below them is a keypad (digits, ⌫, ± one Load
/// Step or one rep, Next) or, for RPE, a grid from 6 to 10 in half steps.
/// Typing changes only `sheet`'s signals. `save` and `save_next` go on the two
/// Save buttons and carry `web`'s handlers. It doesn't cover the page above it.
#[component]
pub async fn set_sheet(
    cx: &Cx,
    sheet: SetSheet,
    #[default] save: Attributes,
    #[default] save_next: Attributes,
) -> Result<impl View> {
    let SetSheet {
        open,
        exercise,
        number,
        extra,
        target,
        rpe,
        field,
        ..
    } = sheet.clone();
    Ok(view! {
        <div
            role="dialog"
            aria-labelledby="set-sheet-title"
            :hidden=$(!open.get())
            class=(class!(
                "sheet-inset fixed inset-x-0 bottom-0 z-20 mx-auto flex max-w-md flex-col gap-3",
                "rounded-t-2xl border-t border-border bg-card text-card-foreground shadow-float",
            ))
        >
            <div class="flex items-center gap-2">
                <h2 id="set-sheet-title" class="min-w-0 flex-1 truncate text-base font-semibold">
                    $(exercise.get()) " · Set " $(number.get())
                </h2>
                <span
                    :hidden=$(!extra.get())
                    class="rounded-full border border-dashed border-border px-2 py-0.5 text-xs font-medium text-muted-foreground"
                >
                    "Extra Set"
                </span>
                button(
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        @click=$(|_e: Event| open.set(false))
                    },
                    "Close"
                )
            </div>
            <p class="text-sm text-muted-foreground">
                "Target "
                <span class="font-medium text-foreground">
                    $(if target.get().is_empty() { "none".to_owned() } else { target.get() })
                </span>
            </p>
            draft_fields(sheet: sheet.clone())
            keypad(sheet: sheet.clone())
            <div role="group" aria-label="RPE" :hidden=$(field.get() != 2i64) class="grid grid-cols-3 gap-1.5">
                rpe_key(tenths: 60, rpe: rpe.clone(), "6")
                rpe_key(tenths: 65, rpe: rpe.clone(), "6.5")
                rpe_key(tenths: 70, rpe: rpe.clone(), "7")
                rpe_key(tenths: 75, rpe: rpe.clone(), "7.5")
                rpe_key(tenths: 80, rpe: rpe.clone(), "8")
                rpe_key(tenths: 85, rpe: rpe.clone(), "8.5")
                rpe_key(tenths: 90, rpe: rpe.clone(), "9")
                rpe_key(tenths: 95, rpe: rpe.clone(), "9.5")
                rpe_key(tenths: 100, rpe: rpe.clone(), "10")
            </div>
            <div class="grid grid-cols-2 gap-2">
                button(
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Lg,
                    attrs: attributes! { type="button" (save) },
                    "Save"
                )
                button(
                    size: ButtonSize::Lg,
                    attrs: attributes! { type="button" (save_next) },
                    "Save · next set"
                )
            </div>
        </div>
    })
}

#[component]
async fn draft_fields(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        rpe,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <div role="group" aria-label="What was done" class="grid grid-cols-3 gap-2">
            field_button(
                label: "kg",
                attrs: attributes! {
                    :aria-pressed=$(if field.get() == 0i64 { "true" } else { "false" })
                    @click=$(|_e: Event| {
                        field.set(0i64);
                        fresh.set(true);
                    })
                },
                <span :hidden=$(load.get() > 0i64)>"–"</span>
                <span :hidden=$(load.get() == 0i64)>
                    kg_text(grams: $(load.get()), decimals: $(load_decimals.get()))
                </span>
            )
            field_button(
                label: "Reps",
                attrs: attributes! {
                    :aria-pressed=$(if field.get() == 1i64 { "true" } else { "false" })
                    @click=$(|_e: Event| {
                        field.set(1i64);
                        fresh.set(true);
                    })
                },
                <span :hidden=$(reps.get() >= 0i64)>"–"</span>
                <span :hidden=$(reps.get() < 0i64)>$(reps.get())</span>
            )
            field_button(
                label: "RPE",
                attrs: attributes! {
                    :aria-pressed=$(if field.get() == 2i64 { "true" } else { "false" })
                    @click=$(|_e: Event| field.set(2i64))
                },
                <span :hidden=$(rpe.get() > 0i64)>"–"</span>
                <span :hidden=$(rpe.get() == 0i64)>
                    $(rpe.get() / 10i64)
                    <span :hidden=$(rpe.get() % 10i64 == 0i64)>".5"</span>
                </span>
            )
        </div>
    })
}

#[component]
async fn keypad(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet { field, fresh, .. } = sheet.clone();
    Ok(view! {
        <div role="group" aria-label="Keypad" :hidden=$(field.get() == 2i64) class="grid grid-cols-4 gap-1.5">
            for digit in [1, 2, 3] {
                digit_key(sheet: sheet.clone(), digit: digit)
            }
            delete_key(sheet: sheet.clone())
            for digit in [4, 5, 6] {
                digit_key(sheet: sheet.clone(), digit: digit)
            }
            step_key(sheet: sheet.clone(), direction: -1)
            for digit in [7, 8, 9] {
                digit_key(sheet: sheet.clone(), digit: digit)
            }
            step_key(sheet: sheet.clone(), direction: 1)
            point_key(sheet: sheet.clone())
            digit_key(sheet: sheet.clone(), digit: 0)
            <button
                type="button"
                class=(class!(KEY, "col-span-2 bg-primary text-base text-primary-foreground active:bg-primary/80"))
                @click=$(|_e: Event| {
                    field.set(field.get() + 1i64);
                    fresh.set(true);
                })
            >
                "Next"
            </button>
        </div>
    })
}

#[component]
async fn delete_key(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            aria-label="Delete"
            class=(class!(KEY, FUNCTION_KEY))
            @click=$(|_e: Event| {
                if field.get() == 0i64 {
                    let decimals = load_decimals.get();
                    if decimals == 2i64 {
                        load.set(load.get() - load.get() % 100i64);
                        load_decimals.set(1i64);
                    } else if decimals == 1i64 {
                        load.set(load.get() - load.get() % 1000i64);
                        load_decimals.set(0i64);
                    } else if decimals == 0i64 {
                        load_decimals.set(-1i64);
                    } else {
                        load.set(load.get() / 10000i64 * 1000i64);
                    }
                } else if reps.get() < 10i64 {
                    reps.set(-1i64);
                } else {
                    reps.set(reps.get() / 10i64);
                }
                fresh.set(false);
            })
        >
            "⌫"
        </button>
    })
}

#[component]
async fn step_key(cx: &Cx, sheet: SetSheet, direction: i64) -> Result<impl View> {
    let SetSheet {
        load_step,
        load,
        load_decimals,
        reps,
        field,
        fresh,
        ..
    } = sheet;
    let (label, sign) = if direction < 0 {
        ("Less", "−")
    } else {
        ("More", "+")
    };
    let step_decimals = expr!({
        let step = load_step.get();
        if step % 1000i64 == 0i64 {
            -1i64
        } else if step % 100i64 == 0i64 {
            1i64
        } else {
            2i64
        }
    });
    Ok(view! {
        <button
            type="button"
            aria-label=(label)
            class=(class!(KEY, FUNCTION_KEY))
            @click=$(|_e: Event| {
                if field.get() == 0i64 {
                    let stepped = load.get() + load_step.get() * direction;
                    let next = if stepped < 0i64 { 0i64 } else if stepped < 10_000_000i64 { stepped } else { load.get() };
                    load.set(next);
                    load_decimals.set(if next % 1000i64 == 0i64 { -1i64 } else if next % 100i64 == 0i64 { 1i64 } else { 2i64 });
                } else {
                    let stepped = if reps.get() < 0i64 { 0i64 } else { reps.get() + direction };
                    let next = if stepped < 0i64 { 0i64 } else if stepped > 999i64 { 999i64 } else { stepped };
                    reps.set(next);
                }
                fresh.set(true);
            })
        >
            <span :hidden=$(field.get() != 0i64)>(sign) kg_text(grams: $(load_step.get()), decimals: step_decimals)</span>
            <span :hidden=$(field.get() == 0i64)>(sign) "1"</span>
        </button>
    })
}

#[component]
async fn point_key(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            aria-label="Point"
            class=(class!(KEY, PLAIN_KEY))
            :disabled=$(field.get() != 0i64)
            @click=$(|_e: Event| {
                if fresh.get() {
                    load.set(0i64);
                    load_decimals.set(0i64);
                } else if load_decimals.get() < 0i64 {
                    load_decimals.set(0i64);
                }
                fresh.set(false);
            })
        >
            "."
        </button>
    })
}

#[component]
async fn kg_text(
    cx: &Cx,
    #[into] grams: Expr<i64>,
    #[into] decimals: Expr<i64>,
) -> Result<impl View> {
    Ok(view! {
        $(grams / 1000i64)
        <span :hidden=$(decimals < 0i64)>"."</span>
        <span :hidden=$(decimals < 1i64)>$((grams % 1000i64) / 100i64)</span>
        <span :hidden=$(decimals < 2i64)>$((grams % 100i64) / 10i64)</span>
    })
}

#[component]
async fn field_button(
    cx: &Cx,
    label: &'static str,
    #[default] attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <button
            type="button"
            class=(class!(
                "flex min-w-0 flex-col items-start rounded-xl border px-3 py-1.5 text-left outline-none",
                "border-border bg-background aria-pressed:border-foreground aria-pressed:bg-card",
                "focus-visible:ring-2 focus-visible:ring-ring",
            ))
            (attrs)
        >
            <span class="text-xs text-muted-foreground">(label)</span>
            <span class="text-2xl font-semibold tabular-nums">(child)</span>
        </button>
    })
}

#[component]
async fn digit_key(cx: &Cx, sheet: SetSheet, digit: i64) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            class=(class!(KEY, PLAIN_KEY))
            @click=$(|_e: Event| {
                if field.get() == 0i64 {
                    let typed = if fresh.get() { 0i64 } else { load.get() };
                    let decimals = if fresh.get() { -1i64 } else { load_decimals.get() };
                    if decimals < 0i64 {
                        if typed < 1_000_000i64 {
                            load.set(typed * 10i64 + digit * 1000i64);
                            load_decimals.set(-1i64);
                        }
                    } else if decimals == 0i64 {
                        load.set(typed + digit * 100i64);
                        load_decimals.set(1i64);
                    } else if decimals == 1i64 {
                        load.set(typed + digit * 10i64);
                        load_decimals.set(2i64);
                    }
                } else {
                    let typed = if fresh.get() { 0i64 } else if reps.get() < 0i64 { 0i64 } else { reps.get() };
                    if typed < 100i64 {
                        reps.set(typed * 10i64 + digit);
                    }
                }
                fresh.set(false);
            })
        >
            (digit)
        </button>
    })
}

#[component]
async fn rpe_key(
    cx: &Cx,
    tenths: i64,
    rpe: Signal<i64>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <button
            type="button"
            class=(class!(
                KEY,
                "border border-border bg-background",
                "aria-pressed:border-transparent aria-pressed:bg-primary aria-pressed:text-primary-foreground",
            ))
            :aria-pressed=$(if rpe.get() == tenths { "true" } else { "false" })
            @click=$(|_e: Event| {
                if rpe.get() == tenths {
                    rpe.set(0i64);
                } else {
                    rpe.set(tenths);
                }
            })
        >
            (child)
        </button>
    })
}

fn example_sheet(cx: &Cx, load: i64, reps: i64, rpe: i64, field: i64) -> SetSheet {
    SetSheet {
        open: signal(cx, || true),
        set: signal(cx, || 1i64),
        exercise: signal(cx, || "Squat".to_owned()),
        number: signal(cx, || 2i64),
        extra: signal(cx, || false),
        target: signal(cx, String::new),
        load_step: signal(cx, || 1250i64),
        load: signal(cx, move || load),
        load_decimals: signal(cx, move || load_decimals(load)),
        reps: signal(cx, move || reps),
        rpe: signal(cx, move || rpe),
        field: signal(cx, move || field),
        fresh: signal(cx, || true),
    }
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "set-sheet",
        name: "empty",
        render: |cx| {
            view! { screen_frame(set_sheet(sheet: example_sheet(cx, 0, -1, 0, field::LOAD))) }
                .boxed()
        },
    },
    Example {
        component: "set-sheet",
        name: "rpe",
        render: |cx| {
            view! { screen_frame(set_sheet(sheet: example_sheet(cx, 102_500, 5, 85, field::RPE))) }
                .boxed()
        },
    },
];
