use domain::model::{Rpe, SetType};
use topcoat::{
    Result,
    context::Cx,
    runtime::{Event, Expr, Signal, expr, record, signal},
    view::{
        Attributes, BoxView, Child, StaticClass, View, ViewExt as _, attributes, class, component,
        view,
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
    /// Full reps, or a Myo-rep Set's Activation.
    pub const REPS: i64 = 1;
    /// The RPE, picked from a grid instead of typed. A To Failure Set skips it.
    pub const RPE: i64 = 2;
    /// A To Failure Set's Partial Reps, its last field.
    pub const PARTIAL_REPS: i64 = 3;
    /// The Mini-set being typed, after a Myo-rep Set's RPE.
    pub const MINI_SET: i64 = 4;
}

/// A Set Type as a [`SetSheet`] holds it: its place in [`SetType::ALL`].
pub fn set_type_code(set_type: SetType) -> i64 {
    let place = SetType::ALL.iter().position(|found| *found == set_type);
    place.map_or(0, |place| i64::try_from(place).unwrap_or(0))
}

/// The Set Type a [`set_type_code`] stands for, as the sheet's drop-down sends
/// it.
pub fn set_type_of_code(code: &str) -> Option<SetType> {
    SetType::ALL.get(code.parse::<usize>().ok()?).copied()
}

const MYO_REP: i64 = 2;
const TO_FAILURE: i64 = 3;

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
    /// Its Set Type, as a [`set_type_code`].
    pub set_type: Signal<i64>,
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
    /// -1 is none.
    pub partial_reps: Signal<i64>,
    /// The Mini-sets added so far.
    pub mini_sets: Signal<Vec<i64>>,
    /// The Mini-set being typed, not yet added. -1 is none.
    pub mini_set: Signal<i64>,
    /// The saved Set's e1RM as shown, such as `≈185`, or empty if it has none.
    pub estimate: Signal<String>,
    /// Whether the Load, reps or RPE changed since the sheet opened, so the
    /// saved [`estimate`](Self::estimate) no longer applies.
    pub edited: Signal<bool>,
    /// A Backoff Set's suggested Load as text, such as `Suggested 137.5 kg
    /// (75% of ≈185)`, or empty if there's none.
    pub suggestion: Signal<String>,
    /// The suggested Load in grams. 0 is none.
    pub suggested_load: Signal<i64>,
    /// The Exercise's Best as text, such as `105 × 5+ · ≈e1RM 128`, or empty
    /// if it has none.
    pub best: Signal<String>,
    /// What Same as last fills the draft with.
    pub same_as_last: Signal<SameAsLast>,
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
    pub set_type: i64,
    pub target: String,
    pub load_step: i64,
    pub load: i64,
    pub load_decimals: i64,
    pub reps: i64,
    pub rpe: i64,
    pub partial_reps: i64,
    pub mini_sets: Vec<i64>,
    pub estimate: String,
    pub suggestion: String,
    pub suggested_load: i64,
    pub best: String,
    pub same_as_last: SameAsLast,
}

/// The Set of Last Time at the same position as a [`SetSheet`]'s, which Same
/// as last fills its draft from: what was done as text, such as `100×5 @8`,
/// and as the sheet holds it. An empty `text` means there's none.
#[record]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SameAsLast {
    pub text: String,
    pub load: i64,
    pub reps: i64,
    pub rpe: i64,
    pub partial_reps: i64,
    pub mini_sets: Vec<i64>,
}

impl SameAsLast {
    /// Nothing to fill from.
    pub const NONE: Self = Self {
        text: String::new(),
        load: 0,
        reps: -1,
        rpe: 0,
        partial_reps: -1,
        mini_sets: Vec::new(),
    };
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
            set_type: signal(cx, || 0i64),
            target: signal(cx, String::new),
            load_step: signal(cx, || 500i64),
            load: signal(cx, || 0i64),
            load_decimals: signal(cx, || -1i64),
            reps: signal(cx, || -1i64),
            rpe: signal(cx, || 0i64),
            partial_reps: signal(cx, || -1i64),
            mini_sets: signal(cx, Vec::<i64>::new),
            mini_set: signal(cx, || -1i64),
            estimate: signal(cx, String::new),
            edited: signal(cx, || false),
            suggestion: signal(cx, String::new),
            suggested_load: signal(cx, || 0i64),
            best: signal(cx, String::new),
            same_as_last: signal(cx, || SameAsLast::NONE),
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

const CHIP: StaticClass = class!(
    "rounded-full border px-3 py-1.5 text-sm font-medium text-foreground outline-none",
    "focus-visible:ring-2 focus-visible:ring-ring",
);

/// The bottom sheet for entering one Set, from Prototype: logging a Session on
/// iPhone (#11), variant C. Its header has the exercise and set number and a
/// drop-down of Set Types. Below are the target, the saved Set's e1RM, the
/// Exercise's Best, then as chips a Backoff Set's suggested Load, which fills
/// the Load, and Same as last, which fills the whole draft. Then the fields
/// its Set Type has: Load, reps and RPE; a Myo-rep Set's Mini-sets; or a To
/// Failure Set's Partial Reps in place of an RPE. Below them is a keypad
/// (digits, ⌫, ± one Load Step or one rep, Next, or Add mini-set) or, for
/// RPE, a grid from 6 to 10 in half steps. Typing changes only `sheet`'s
/// signals. `change_type` goes on the drop-down, and `save` and `save_next` on
/// the two Save buttons, carrying `web`'s handlers. At most `max_mini_sets`
/// Mini-sets can be added. It doesn't cover the page above it.
#[component]
pub async fn set_sheet(
    cx: &Cx,
    sheet: SetSheet,
    max_mini_sets: usize,
    #[default] change_type: Attributes,
    #[default] save: Attributes,
    #[default] save_next: Attributes,
) -> Result<impl View> {
    let SetSheet {
        open,
        exercise,
        number,
        extra,
        set_type,
        target,
        estimate,
        edited,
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
                <select
                    aria-label="Set type"
                    :value=$(set_type.get())
                    class=(class!(
                        "h-8 rounded-lg border border-border bg-background px-2 text-sm font-medium",
                        "outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    ))
                    (change_type)
                >
                    for set_type in SetType::ALL {
                        <option value=(set_type_code(set_type))>(set_type.label())</option>
                    }
                </select>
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
            <div class="flex items-baseline justify-between gap-2 text-sm text-muted-foreground">
                <p>
                    "Target "
                    <span class="font-medium text-foreground">
                        $(if target.get().is_empty() { "none".to_owned() } else { target.get() })
                    </span>
                </p>
                <p :hidden=$(if edited.get() { true } else { estimate.get().is_empty() })>
                    "e1RM " <span class="font-medium text-foreground tabular-nums">$(estimate.get())</span>
                </p>
            </div>
            best_and_chips(sheet: sheet.clone())
            draft_fields(sheet: sheet.clone())
            keypad(sheet: sheet.clone(), max_mini_sets: max_mini_sets)
            <div role="group" aria-label="RPE" :hidden=$(field.get() != 2i64) class="grid grid-cols-3 gap-1.5">
                for each in Rpe::all() {
                    rpe_key(tenths: i64::from(each.tenths()), sheet: sheet.clone(), (each.to_string()))
                }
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
    }
    .boxed())
}

#[component]
async fn best_and_chips(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        suggested_load,
        best,
        same_as_last,
        ..
    } = sheet.clone();
    Ok(view! {
        <p :hidden=$(best.get().is_empty()) class="text-sm text-muted-foreground">
            "Best " <span class="font-medium text-foreground tabular-nums">$(best.get())</span>
        </p>
        <div
            :hidden=$(if suggested_load.get() == 0i64 { same_as_last.read().text.is_empty() } else { false })
            class="flex flex-wrap gap-2"
        >
            suggestion_chip(sheet: sheet.clone())
            same_as_last_chip(sheet: sheet)
        </div>
    }
    .boxed())
}

#[component]
async fn suggestion_chip(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        edited,
        suggestion,
        suggested_load,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            :hidden=$(suggested_load.get() == 0i64)
            class=(class!(CHIP, "border-primary/40 bg-primary/8 active:bg-primary/15"))
            @click=$(|_e: Event| {
                let suggested = suggested_load.get();
                load.set(suggested);
                load_decimals.set(if suggested % 1000i64 == 0i64 { -1i64 } else if suggested % 100i64 == 0i64 { 1i64 } else { 2i64 });
                edited.set(true);
                field.set(0i64);
                fresh.set(true);
            })
        >
            $(suggestion.get()) " · Use"
        </button>
    }
    .boxed())
}

#[component]
async fn same_as_last_chip(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        rpe,
        partial_reps,
        mini_sets,
        mini_set,
        edited,
        same_as_last,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            :hidden=$(same_as_last.read().text.is_empty())
            class=(class!(CHIP, "border-border bg-background active:bg-foreground/5"))
            @click=$(|_e: Event| {
                let last = same_as_last.get();
                load.set(last.load);
                load_decimals.set(if last.load % 1000i64 == 0i64 { -1i64 } else if last.load % 100i64 == 0i64 { 1i64 } else { 2i64 });
                reps.set(last.reps);
                rpe.set(last.rpe);
                partial_reps.set(last.partial_reps);
                mini_set.set(-1i64);
                mini_sets.set(last.mini_sets);
                edited.set(true);
                field.set(0i64);
                fresh.set(true);
            })
        >
            "Same as last · " $(same_as_last.read().text.to_owned())
        </button>
    }
    .boxed())
}

#[component]
async fn draft_fields(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let fields = sheet.clone();
    let SetSheet {
        set_type,
        load,
        load_decimals,
        reps,
        rpe,
        partial_reps,
        field,
        fresh,
        ..
    } = sheet;
    let reps_label = expr!(if set_type.get() == MYO_REP {
        "Activation".to_owned()
    } else if set_type.get() == TO_FAILURE {
        "Full reps".to_owned()
    } else {
        "Reps".to_owned()
    });
    Ok(view! {
        <div role="group" aria-label="What was done" class="grid grid-cols-3 gap-2">
            field_button(
                label: "kg".to_owned(),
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
                label: reps_label,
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
                label: "RPE".to_owned(),
                attrs: attributes! {
                    :hidden=$(set_type.get() == TO_FAILURE)
                    :aria-pressed=$(if field.get() == 2i64 { "true" } else { "false" })
                    @click=$(|_e: Event| field.set(2i64))
                },
                <span :hidden=$(rpe.get() > 0i64)>"–"</span>
                <span :hidden=$(rpe.get() == 0i64)>
                    $(rpe.get() / 10i64)
                    <span :hidden=$(rpe.get() % 10i64 == 0i64)>".5"</span>
                </span>
            )
            field_button(
                label: "Partials".to_owned(),
                attrs: attributes! {
                    :hidden=$(set_type.get() != TO_FAILURE)
                    :aria-pressed=$(if field.get() == 3i64 { "true" } else { "false" })
                    @click=$(|_e: Event| {
                        field.set(3i64);
                        fresh.set(true);
                    })
                },
                <span :hidden=$(partial_reps.get() >= 0i64)>"–"</span>
                <span :hidden=$(partial_reps.get() < 0i64)>$(partial_reps.get())</span>
            )
            mini_sets_field(sheet: fields)
        </div>
    }
    .boxed())
}

#[component]
async fn mini_sets_field(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        set_type,
        mini_sets,
        mini_set,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
    field_button(
        label: "Mini-sets".to_owned(),
        wide: true,
        attrs: attributes! {
            :hidden=$(set_type.get() != MYO_REP)
            :aria-pressed=$(if field.get() == 4i64 { "true" } else { "false" })
            @click=$(|_e: Event| {
                field.set(4i64);
                fresh.set(true);
            })
        },
        <span :hidden=$(if mini_sets.get().is_empty() { mini_set.get() >= 0i64 } else { true })>"–"</span>
        <span :hidden=$(mini_sets.get().is_empty())>
            "+" $({
                let added = mini_sets.get();
                raw!(
                    "${added}.items.slice(${added}.start, ${added}.end).map((reps) => reps.v).join(',')",
                    added.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
                )
            })
        </span>
        <span :hidden=$(mini_set.get() < 0i64)>
            $(if mini_sets.get().is_empty() { "+".to_owned() } else { ",".to_owned() })
            <span class="underline decoration-2 underline-offset-4">$(mini_set.get())</span>
        </span>
    )
    }
    .boxed())
}

#[component]
async fn keypad(cx: &Cx, sheet: SetSheet, max_mini_sets: usize) -> Result<impl View> {
    let SetSheet {
        set_type,
        mini_sets,
        mini_set,
        field,
        fresh,
        ..
    } = sheet.clone();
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
                :disabled=$(if field.get() == 3i64 {
                    true
                } else if field.get() != 4i64 {
                    false
                } else if mini_set.get() < 0i64 {
                    true
                } else {
                    mini_sets.get().len() >= max_mini_sets
                })
                @click=$(|_e: Event| {
                    let at = field.get();
                    if at == 4i64 {
                        let added = mini_sets.get();
                        let typed = mini_set.get();
                        mini_sets.set(raw!(
                            "new ${added}.constructor(${added}.items.slice(${added}.start, ${added}.end).concat(${typed}), ${added}.usizeType)",
                            {
                                let mut added = added;
                                added.push(typed);
                                added
                            }
                        ));
                        mini_set.set(-1i64);
                    } else if at == 1i64 {
                        field.set(if set_type.get() == TO_FAILURE { 3i64 } else { 2i64 });
                    } else {
                        field.set(at + 1i64);
                    }
                    fresh.set(true);
                })
            >
                <span :hidden=$(field.get() == 4i64)>"Next"</span>
                <span :hidden=$(field.get() != 4i64)>"Add mini-set"</span>
            </button>
        </div>
    }
    .boxed())
}

#[component]
async fn delete_key(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        partial_reps,
        mini_sets,
        mini_set,
        edited,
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
                let at = field.get();
                if at == 0i64 {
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
                    edited.set(true);
                } else if if at == 4i64 { mini_set.get() < 0i64 } else { false } {
                    let added = mini_sets.get();
                    if !added.is_empty() {
                        mini_sets.set(raw!(
                            "new ${added}.constructor(${added}.items.slice(${added}.start, ${added}.end - 1), ${added}.usizeType)",
                            {
                                let mut added = added;
                                added.pop();
                                added
                            }
                        ));
                    }
                } else {
                    let current = if at == 1i64 { reps.get() } else if at == 3i64 { partial_reps.get() } else { mini_set.get() };
                    let next = if current < 10i64 { -1i64 } else { current / 10i64 };
                    if at == 1i64 {
                        reps.set(next);
                        edited.set(true);
                    } else if at == 3i64 {
                        partial_reps.set(next);
                    } else {
                        mini_set.set(next);
                    }
                }
                fresh.set(false);
            })
        >
            "⌫"
        </button>
    }
    .boxed())
}

#[component]
async fn step_key(cx: &Cx, sheet: SetSheet, direction: i64) -> Result<impl View> {
    let SetSheet {
        load_step,
        load,
        load_decimals,
        reps,
        partial_reps,
        mini_set,
        edited,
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
                let at = field.get();
                if at == 0i64 {
                    let stepped = load.get() + load_step.get() * direction;
                    let next = if stepped < 0i64 { 0i64 } else if stepped < 10_000_000i64 { stepped } else { load.get() };
                    load.set(next);
                    load_decimals.set(if next % 1000i64 == 0i64 { -1i64 } else if next % 100i64 == 0i64 { 1i64 } else { 2i64 });
                    edited.set(true);
                } else {
                    let current = if at == 1i64 { reps.get() } else if at == 3i64 { partial_reps.get() } else { mini_set.get() };
                    let stepped = if current < 0i64 { 0i64 } else { current + direction };
                    let next = if stepped < 0i64 { 0i64 } else if stepped > 999i64 { 999i64 } else { stepped };
                    if at == 1i64 {
                        reps.set(next);
                        edited.set(true);
                    } else if at == 3i64 {
                        partial_reps.set(next);
                    } else {
                        mini_set.set(next);
                    }
                }
                fresh.set(true);
            })
        >
            <span :hidden=$(field.get() != 0i64)>(sign) kg_text(grams: $(load_step.get()), decimals: step_decimals)</span>
            <span :hidden=$(field.get() == 0i64)>(sign) "1"</span>
        </button>
    }
    .boxed())
}

#[component]
async fn point_key(cx: &Cx, sheet: SetSheet) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        edited,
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
                edited.set(true);
                fresh.set(false);
            })
        >
            "."
        </button>
    }
    .boxed())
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
    #[into] label: Expr<String>,
    #[default] wide: bool,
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
                "col-span-3" if wide,
            ))
            (attrs)
        >
            <span class="text-xs text-muted-foreground">$(label)</span>
            <span class="max-w-full truncate text-2xl font-semibold tabular-nums">(child)</span>
        </button>
    })
}

#[component]
async fn digit_key(cx: &Cx, sheet: SetSheet, digit: i64) -> Result<impl View> {
    let SetSheet {
        load,
        load_decimals,
        reps,
        partial_reps,
        mini_set,
        edited,
        field,
        fresh,
        ..
    } = sheet;
    Ok(view! {
        <button
            type="button"
            class=(class!(KEY, PLAIN_KEY))
            @click=$(|_e: Event| {
                let at = field.get();
                if at == 0i64 {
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
                    edited.set(true);
                } else {
                    let current = if at == 1i64 { reps.get() } else if at == 3i64 { partial_reps.get() } else { mini_set.get() };
                    let typed = if fresh.get() { 0i64 } else if current < 0i64 { 0i64 } else { current };
                    if typed < 100i64 {
                        let next = typed * 10i64 + digit;
                        if at == 1i64 {
                            reps.set(next);
                            edited.set(true);
                        } else if at == 3i64 {
                            partial_reps.set(next);
                        } else {
                            mini_set.set(next);
                        }
                    }
                }
                fresh.set(false);
            })
        >
            (digit)
        </button>
    }
    .boxed())
}

#[component]
async fn rpe_key(
    cx: &Cx,
    tenths: i64,
    sheet: SetSheet,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let SetSheet {
        set_type,
        rpe,
        edited,
        field,
        fresh,
        ..
    } = sheet;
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
                edited.set(true);
                if rpe.get() == tenths {
                    rpe.set(0i64);
                } else {
                    rpe.set(tenths);
                    if set_type.get() == MYO_REP {
                        field.set(4i64);
                        fresh.set(true);
                    }
                }
            })
        >
            (child)
        </button>
    }
    .boxed())
}

#[derive(Clone)]
struct ExampleDraft {
    set_type: SetType,
    target: &'static str,
    load: i64,
    reps: i64,
    rpe: i64,
    partial_reps: i64,
    mini_sets: Vec<i64>,
    mini_set: i64,
    estimate: &'static str,
    suggestion: &'static str,
    suggested_load: i64,
    best: &'static str,
    same_as_last: SameAsLast,
    field: i64,
}

fn example_sheet(cx: &Cx, draft: ExampleDraft) -> SetSheet {
    let ExampleDraft {
        set_type,
        target,
        load,
        reps,
        rpe,
        partial_reps,
        mini_sets,
        mini_set,
        estimate,
        suggestion,
        suggested_load,
        best,
        same_as_last,
        field,
    } = draft;
    SetSheet {
        open: signal(cx, || true),
        set: signal(cx, || 1i64),
        exercise: signal(cx, || "Squat".to_owned()),
        number: signal(cx, || 2i64),
        extra: signal(cx, || false),
        set_type: signal(cx, move || set_type_code(set_type)),
        target: signal(cx, move || target.to_owned()),
        load_step: signal(cx, || 1250i64),
        load: signal(cx, move || load),
        load_decimals: signal(cx, move || load_decimals(load)),
        reps: signal(cx, move || reps),
        rpe: signal(cx, move || rpe),
        partial_reps: signal(cx, move || partial_reps),
        mini_sets: signal(cx, move || mini_sets),
        mini_set: signal(cx, move || mini_set),
        estimate: signal(cx, move || estimate.to_owned()),
        edited: signal(cx, || false),
        suggestion: signal(cx, move || suggestion.to_owned()),
        suggested_load: signal(cx, move || suggested_load),
        best: signal(cx, move || best.to_owned()),
        same_as_last: signal(cx, move || same_as_last),
        field: signal(cx, move || field),
        fresh: signal(cx, || true),
    }
}

const EMPTY: ExampleDraft = ExampleDraft {
    set_type: SetType::Straight,
    target: "",
    load: 0,
    reps: -1,
    rpe: 0,
    partial_reps: -1,
    mini_sets: Vec::new(),
    mini_set: -1,
    estimate: "",
    suggestion: "",
    suggested_load: 0,
    best: "",
    same_as_last: SameAsLast::NONE,
    field: field::LOAD,
};

fn example(cx: &Cx, draft: ExampleDraft) -> BoxView<'_> {
    let sheet = example_sheet(cx, draft);
    view! { screen_frame(set_sheet(sheet: sheet, max_mini_sets: 12)) }.boxed()
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "set-sheet",
        name: "empty",
        render: |cx| example(cx, EMPTY),
    },
    Example {
        component: "set-sheet",
        name: "rpe",
        render: |cx| {
            example(
                cx,
                ExampleDraft {
                    target: "1–3 @8",
                    load: 102_500,
                    reps: 5,
                    rpe: 85,
                    estimate: "≈124",
                    field: field::RPE,
                    ..EMPTY
                },
            )
        },
    },
    Example {
        component: "set-sheet",
        name: "backoff",
        render: |cx| {
            example(
                cx,
                ExampleDraft {
                    set_type: SetType::Backoff,
                    target: "4–6 @8 · 85%",
                    suggestion: "Suggested 146.25 kg (85% of ≈172)",
                    suggested_load: 146_250,
                    ..EMPTY
                },
            )
        },
    },
    Example {
        component: "set-sheet",
        name: "same-as-last",
        render: |cx| {
            example(
                cx,
                ExampleDraft {
                    target: "3–5 @8",
                    best: "105 × 3+ · ≈e1RM 128",
                    same_as_last: SameAsLast {
                        text: "102.5×5 @8.5".to_owned(),
                        load: 102_500,
                        reps: 5,
                        rpe: 85,
                        ..SameAsLast::NONE
                    },
                    ..EMPTY
                },
            )
        },
    },
    Example {
        component: "set-sheet",
        name: "myo-rep",
        render: |cx| {
            example(
                cx,
                ExampleDraft {
                    set_type: SetType::MyoRep,
                    target: "12–15 @9 + 4 × 5",
                    load: 60_000,
                    reps: 14,
                    rpe: 90,
                    mini_sets: vec![5, 4],
                    mini_set: 4,
                    field: field::MINI_SET,
                    ..EMPTY
                },
            )
        },
    },
    Example {
        component: "set-sheet",
        name: "to-failure",
        render: |cx| {
            example(
                cx,
                ExampleDraft {
                    set_type: SetType::ToFailure,
                    target: "10–15",
                    load: 40_000,
                    reps: 12,
                    partial_reps: 3,
                    field: field::PARTIAL_REPS,
                    ..EMPTY
                },
            )
        },
    },
];
