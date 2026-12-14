use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, component, view},
};

use crate::examples::Example;

/// Last Time as a [`history_lines`] shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastTimeLine {
    /// When and in which Session, such as `12 Nov · Upper B`.
    pub when: String,
    /// What was done in each Set, such as `100×5 @8`.
    pub sets: Vec<String>,
}

/// A Session Exercise's history while it's logged, under its heading: its
/// `last_time` as `12 Nov · Upper B: 100×5 @8 · 90×8 @8`, and its `best`, such
/// as `105 × 5+ · ≈e1RM 128`, one labelled line each. A long Last Time wraps
/// between Sets, never inside one. Either may be missing, and without both
/// nothing renders.
#[component]
pub async fn history_lines(
    cx: &Cx,
    #[default] last_time: Option<LastTimeLine>,
    #[default] best: Option<String>,
) -> Result<impl View> {
    Ok(view! {
        if last_time.is_some() || best.is_some() {
            <dl class="flex flex-col gap-0.5 text-sm leading-snug text-muted-foreground">
                if let Some(last_time) = last_time {
                    <div>
                        <dt class="inline font-medium text-foreground">"Last time"</dt>
                        " "
                        <dd class="inline">
                            (last_time.when) ":"
                            for (index, set) in last_time.sets.into_iter().enumerate() {
                                if index > 0 {
                                    " ·"
                                }
                                " "
                                <span class="whitespace-nowrap">(set)</span>
                            }
                        </dd>
                    </div>
                }
                if let Some(best) = best {
                    <div>
                        <dt class="inline font-medium text-foreground">"Best"</dt>
                        " "
                        <dd class="inline">(best)</dd>
                    </div>
                }
            </dl>
        }
    })
}

fn line(when: &str, sets: &[&str]) -> LastTimeLine {
    LastTimeLine {
        when: when.to_owned(),
        sets: sets.iter().map(|set| (*set).to_owned()).collect(),
    }
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "history-lines",
        name: "last-time-and-best",
        render: |cx| {
            view! {
                history_lines(
                    last_time: Some(line(
                        "12 Nov · Powerlifting Day 1",
                        &["150×3 @9", "127.5×5 @8", "127.5×5 @8", "127.5×4 @8.5", "60×14 @9 +5,4,4"],
                    )),
                    best: Some("150 × 3+ · ≈e1RM 172".to_owned()),
                )
            }
            .boxed()
        },
    },
    Example {
        component: "history-lines",
        name: "last-time-only",
        render: |cx| {
            view! {
                history_lines(last_time: Some(line("4 Jan 2025 · Ad hoc Session", &["100×3", "100×3"])))
            }
            .boxed()
        },
    },
];
