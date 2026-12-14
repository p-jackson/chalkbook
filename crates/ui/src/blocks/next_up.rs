use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, attributes, class, component, view},
};

use crate::{
    components::button::{ButtonSize, button},
    examples::Example,
    layout::stack::stack,
};

/// One Planned Exercise in a [`next_up_card`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanLine {
    /// The Exercise's name.
    pub name: String,
    /// Its Planned Sets in short, such as `1–3 @8, 3 × Backoff 4–6 @8 · 85%`.
    pub sets: String,
}

/// The Workout Today suggests beginning: its `name`, what it `follows`, each
/// Planned Exercise beside a summary of its Planned Sets, and Begin, which
/// posts to `begin`. The card is a region named after the Workout.
#[component]
pub async fn next_up_card(
    cx: &Cx,
    #[into] name: String,
    #[into] follows: String,
    plan: Vec<PlanLine>,
    begin: String,
) -> Result<impl View> {
    Ok(view! {
        <section
            aria-labelledby="next-up-name"
            class=(class!(
                "flex flex-col gap-3 rounded-2xl border border-border bg-card p-4",
                "text-card-foreground shadow-xs",
            ))
        >
            <div class="flex flex-col gap-0.5">
                <p class="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                    "Next up"
                </p>
                <h2 id="next-up-name" class="text-lg leading-snug font-semibold break-words">
                    (name)
                </h2>
                <p class="text-sm text-muted-foreground">(follows)</p>
            </div>
            if !plan.is_empty() {
                <dl class="flex flex-col divide-y divide-border border-y border-border text-sm">
                    for line in plan {
                        <div class="flex items-baseline justify-between gap-3 py-2">
                            <dt class="min-w-0 font-medium break-words">(line.name)</dt>
                            " "
                            <dd class="max-w-3/5 text-right text-muted-foreground">(line.sets)</dd>
                        </div>
                    }
                </dl>
            }
            <form method="post" action=(begin)>
                stack(
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Begin")
                )
            </form>
        </section>
    })
}

fn line(name: &str, sets: &str) -> PlanLine {
    PlanLine {
        name: name.to_owned(),
        sets: sets.to_owned(),
    }
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "next-up-card",
        name: "default",
        render: |cx| {
            view! {
                next_up_card(
                    name: "Powerlifting Day 2",
                    follows: "After Powerlifting Day 1",
                    plan: vec![
                        line("Deadlift", "2–4 @8, 2 × Backoff 4–6 @8 · 85%"),
                        line("Leg Curl", "2 × To Failure 10–15"),
                    ],
                    begin: "#begin".to_owned(),
                )
            }
            .boxed()
        },
    },
    Example {
        component: "next-up-card",
        name: "long-and-empty",
        render: |cx| {
            view! {
                next_up_card(
                    name: "Close-Grip Bench and Paused Squat Volume Day with Extra Arms",
                    follows: "After Upper A",
                    plan: vec![
                        line(
                            "Close-Grip Bench Press with a Two Second Pause",
                            "3 × Myo-rep 12–15 @9 + 4 × 5, To Failure 10–15",
                        ),
                        line("Plank", "No sets"),
                    ],
                    begin: "#begin".to_owned(),
                )
            }
            .boxed()
        },
    },
];
