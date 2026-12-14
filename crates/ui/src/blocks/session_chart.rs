use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, class, component, view},
};

use crate::examples::Example;

/// How a [`session_chart`] marks each value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartMarks {
    /// A dot per value, joined by a line that breaks at a gap. The scale
    /// starts near the lowest value.
    Points,
    /// A bar per value, on a scale from zero.
    Bars,
}

/// One Session on a [`session_chart`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartPoint {
    /// When the Session was, such as `12 Nov`.
    pub date: String,
    /// What's plotted, in any unit shared by every point. Without one the
    /// Session is a gap.
    pub value: Option<i64>,
    /// The value as it's labelled, such as `≈128`.
    pub text: String,
    /// Everything about the value, for a tooltip and screen readers, such as
    /// `12 Nov · Upper B: ≈e1RM 128`.
    pub title: String,
}

/// What a [`session_chart`] shows with fewer than two values.
pub const NOT_ENOUGH: &str = "Not enough Sessions in this range yet";

/// A chart titled `title` of one value per Session, oldest first, evenly
/// spaced, drawn as inline SVG with no script. The first and last dates sit
/// under it. Each value is labelled when there's room for every bar's label;
/// otherwise only the latest and the highest are, and the rest show when their
/// mark is hovered or focused (each is a focusable group with a `<title>`).
/// With fewer than two values it says [`NOT_ENOUGH`] instead.
#[component]
pub async fn session_chart(
    cx: &Cx,
    #[into] title: String,
    marks: ChartMarks,
    points: Vec<ChartPoint>,
) -> Result<impl View> {
    let plot = plot(marks, &points);
    Ok(view! {
        <figure class="flex flex-col gap-2">
            <figcaption class="text-sm font-medium">(title)</figcaption>
            if let Some(plot) = plot {
                <svg
                    viewBox=(format!("0 0 {} {}", coord(WIDTH), coord(HEIGHT)))
                    class="block h-auto w-full overflow-visible select-none"
                >
                    <line
                        x1=(coord(SIDE))
                        y1=(coord(BOTTOM))
                        x2=(coord(WIDTH - SIDE))
                        y2=(coord(BOTTOM))
                        class="stroke-border"
                        stroke-width="1"
                    ></line>
                    if let Some(line) = plot.line {
                        <path d=(line) class="fill-none stroke-primary" stroke-width="2" stroke-linejoin="round"></path>
                    }
                    for placed in &plot.placed {
                        <g tabindex="0" class="group outline-none">
                            <title>(placed.title.clone())</title>
                            <rect
                                x=(coord(placed.slot_x))
                                y="0"
                                width=(coord(plot.slot))
                                height=(coord(BOTTOM))
                                rx="4"
                                class="fill-transparent group-hover:fill-foreground/5 group-focus-visible:fill-foreground/10"
                            ></rect>
                            if marks == ChartMarks::Bars {
                                <rect
                                    x=(coord(placed.x - plot.bar_width / 2))
                                    y=(coord(placed.y))
                                    width=(coord(plot.bar_width))
                                    height=(coord(BOTTOM - placed.y))
                                    rx="2"
                                    class="fill-primary"
                                ></rect>
                            } else {
                                <circle
                                    cx=(coord(placed.x))
                                    cy=(coord(placed.y))
                                    r="3.5"
                                    class="fill-card stroke-primary"
                                    stroke-width="2"
                                ></circle>
                            }
                            if !placed.labelled {
                                value_label(placed: placed.clone(), revealed: true)
                            }
                        </g>
                    }
                    for placed in plot.placed.iter().filter(|placed| placed.labelled) {
                        value_label(placed: placed.clone(), revealed: false)
                    }
                    <text
                        x=(coord(SIDE))
                        y=(coord(HEIGHT - DATE_DROP))
                        text-anchor="start"
                        class="fill-muted-foreground text-xs"
                    >
                        (plot.first_date)
                    </text>
                    <text
                        x=(coord(WIDTH - SIDE))
                        y=(coord(HEIGHT - DATE_DROP))
                        text-anchor="end"
                        class="fill-muted-foreground text-xs"
                    >
                        (plot.last_date)
                    </text>
                </svg>
            } else {
                <p class="text-sm text-muted-foreground">(NOT_ENOUGH)</p>
            }
        </figure>
    })
}

#[component]
async fn value_label(cx: &Cx, placed: Placed, revealed: bool) -> Result<impl View> {
    Ok(view! {
        <text
            x=(coord(placed.x))
            y=(coord(placed.y - LABEL_GAP))
            text-anchor=(anchor(placed.x))
            stroke-width="3"
            stroke-linejoin="round"
            paint-order="stroke"
            class=(class!(
                "fill-foreground stroke-background text-xs font-medium tabular-nums",
                "opacity-0 group-hover:opacity-100 group-focus:opacity-100" if revealed,
            ))
        >
            (placed.text)
        </text>
    })
}

const WIDTH: i64 = 3200;
const HEIGHT: i64 = 1760;
const SIDE: i64 = 40;
const TOP: i64 = 240;
const BOTTOM: i64 = 1500;
const INSET: i64 = 80;
const LABEL_GAP: i64 = 70;
const DATE_DROP: i64 = 50;
const EDGE: i64 = 240;
const ROOM_FOR_EVERY_LABEL: i64 = 400;
const WIDEST_BAR: i64 = 240;
const NARROWEST_BAR: i64 = 10;

struct Plot {
    slot: i64,
    bar_width: i64,
    line: Option<String>,
    placed: Vec<Placed>,
    first_date: String,
    last_date: String,
}

#[derive(Clone)]
struct Placed {
    slot_x: i64,
    x: i64,
    y: i64,
    text: String,
    title: String,
    labelled: bool,
}

fn coord(tenths: i64) -> String {
    format!("{}.{}", tenths.div_euclid(10), tenths.rem_euclid(10))
}

fn anchor(x: i64) -> &'static str {
    if x < EDGE {
        "start"
    } else if x > WIDTH - EDGE {
        "end"
    } else {
        "middle"
    }
}

fn scaled(value: i64, from: i64, to: i64, span: i64) -> i64 {
    if to == from {
        return span / 2;
    }
    let ratio = (i128::from(value) - i128::from(from)) * i128::from(span)
        / (i128::from(to) - i128::from(from));
    i64::try_from(ratio).unwrap_or(span)
}

fn plot(marks: ChartMarks, points: &[ChartPoint]) -> Option<Plot> {
    let values: Vec<(usize, i64)> = points
        .iter()
        .enumerate()
        .filter_map(|(index, point)| Some((index, point.value?)))
        .collect();
    if values.len() < 2 {
        return None;
    }
    let count = i64::try_from(points.len()).ok()?;
    let slot = (WIDTH - 2 * SIDE) / count;
    let highest = values
        .iter()
        .max_by_key(|(index, value)| (*value, *index))?
        .1;
    let lowest = values.iter().map(|(_, value)| *value).min()?;
    let highest_at = values.iter().rev().find(|(_, value)| *value == highest)?.0;
    let latest_at = values.last()?.0;
    let label_every = marks == ChartMarks::Bars && slot >= ROOM_FOR_EVERY_LABEL;
    let y_of = |value: i64| match marks {
        ChartMarks::Bars => {
            let height = scaled(value.max(0), 0, highest.max(1), BOTTOM - TOP);
            BOTTOM - height.max(NARROWEST_BAR)
        }
        ChartMarks::Points => {
            BOTTOM - INSET - scaled(value, lowest, highest, BOTTOM - TOP - 2 * INSET)
        }
    };
    let mut placed = Vec::new();
    let mut line = String::new();
    let mut previous: Option<usize> = None;
    for (index, value) in values {
        let point = points.get(index)?;
        let slot_x = SIDE + slot * i64::try_from(index).ok()?;
        let x = slot_x + slot / 2;
        let y = y_of(value);
        let joined = previous.is_some_and(|previous| previous + 1 == index);
        line.push_str(if joined { "L" } else { "M" });
        line.push_str(&coord(x));
        line.push(' ');
        line.push_str(&coord(y));
        line.push(' ');
        previous = Some(index);
        placed.push(Placed {
            slot_x,
            x,
            y,
            text: point.text.clone(),
            title: point.title.clone(),
            labelled: label_every || index == highest_at || index == latest_at,
        });
    }
    Some(Plot {
        slot,
        bar_width: (slot * 6 / 10).clamp(NARROWEST_BAR, WIDEST_BAR),
        line: (marks == ChartMarks::Points).then(|| line.trim_end().to_owned()),
        placed,
        first_date: points.first()?.date.clone(),
        last_date: points.last()?.date.clone(),
    })
}

fn sample(values: &[Option<i64>], text: fn(i64) -> String) -> Vec<ChartPoint> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let day = 3 + index * 2;
            let date = if day > 30 {
                format!("{} Dec", day - 30)
            } else {
                format!("{day} Nov")
            };
            let text = value.map_or_default(text);
            ChartPoint {
                title: format!("{date} · Powerlifting Day 1: {text}"),
                date,
                value: *value,
                text,
            }
        })
        .collect()
}

fn e1rm(kg: i64) -> String {
    format!("≈{kg}")
}

fn volume(kg: i64) -> String {
    let thousands = kg / 1000;
    if thousands > 0 {
        format!("{thousands},{:03}", kg % 1000)
    } else {
        kg.to_string()
    }
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "session-chart",
        name: "points-with-a-gap",
        render: |cx| {
            let points = sample(
                &[
                    Some(160),
                    Some(163),
                    None,
                    Some(161),
                    Some(166),
                    Some(168),
                    Some(167),
                    Some(172),
                    None,
                    Some(170),
                ],
                e1rm,
            );
            view! { session_chart(title: "Best ≈e1RM", marks: ChartMarks::Points, points: points) }
                .boxed()
        },
    },
    Example {
        component: "session-chart",
        name: "points-all-equal",
        render: |cx| {
            let points = sample(&[Some(12), Some(12), Some(12)], |reps| reps.to_string());
            view! { session_chart(title: "Most reps", marks: ChartMarks::Points, points: points) }
                .boxed()
        },
    },
    Example {
        component: "session-chart",
        name: "bars-every-label",
        render: |cx| {
            let points = sample(
                &[
                    Some(2_430),
                    Some(2_650),
                    Some(2_550),
                    Some(3_100),
                    Some(2_880),
                ],
                volume,
            );
            view! { session_chart(title: "Volume Load (kg)", marks: ChartMarks::Bars, points: points) }
                .boxed()
        },
    },
    Example {
        component: "session-chart",
        name: "bars-crowded",
        render: |cx| {
            let values: Vec<Option<i64>> = (0..24)
                .map(|index| Some(2_000 + (index * 37 % 11) * 120 + index * 25))
                .collect();
            let points = sample(&values, volume);
            view! { session_chart(title: "Volume Load (kg)", marks: ChartMarks::Bars, points: points) }
                .boxed()
        },
    },
    Example {
        component: "session-chart",
        name: "not-enough",
        render: |cx| {
            let points = sample(&[None, Some(150)], e1rm);
            view! { session_chart(title: "Best ≈e1RM", marks: ChartMarks::Points, points: points) }
                .boxed()
        },
    },
];
