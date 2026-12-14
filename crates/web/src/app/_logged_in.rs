use domain::workout::{NextUp, Workout};
use topcoat::{
    Result,
    context::Cx,
    router::{Slot, error::see_other, href, layout, page},
    view::{View, attributes, view},
};
use ui::{
    blocks::{
        choice_row::choice_row,
        link_list::{link_list, link_row},
        next_up::{PlanLine, next_up_card},
    },
    components::button::{ButtonSize, ButtonVariant, button},
    layout::{section::section, stack::stack},
    shell::Tab,
    text::note,
};

use crate::{
    auth::require_user,
    local_time::{self, local_now},
    pool,
    shell::shell,
};

pub(crate) mod account;
pub(crate) mod exercises;
pub(crate) mod progress;
pub(crate) mod sessions;
pub(crate) mod workouts;

#[layout]
async fn logged_in_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    require_user(cx).await?;
    Ok(view! { (slot) })
}

#[page]
pub(crate) async fn home(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    if let Some(unfinished) = db::sessions::unfinished(pool(cx), user).await? {
        let href = sessions::session_id::session_href(cx, unfinished.session.id);
        return Err(see_other(href).into());
    }
    let next_up = db::workouts::next_up(pool(cx), user).await?;
    let suggested = match &next_up {
        NextUp::Workout { id, after } => db::workouts::plan(pool(cx), user, *id)
            .await?
            .map(|plan| (plan, after.clone())),
        NextUp::Nothing | NextUp::AfterAdHoc => None,
    };
    let suggested_id = suggested.as_ref().map(|(plan, _)| plan.workout.id);
    let others: Vec<Workout> = db::workouts::active(pool(cx), user)
        .await?
        .into_iter()
        .filter(|workout| Some(workout.id) != suggested_id)
        .collect();
    let last = db::sessions::last_finished(pool(cx), user).await?;
    let now = local_now(cx);
    Ok(view! {
        shell(
            title: "Today",
            tab: Tab::Today,
            if let Some((plan, after)) = suggested {
                next_up_card(
                    name: plan.workout.name.clone(),
                    follows: format!("After {after}"),
                    plan: plan
                        .exercises
                        .iter()
                        .map(|planned| PlanLine {
                            name: planned.name.clone(),
                            sets: workouts::workout_id::set_summary(planned).join(", "),
                        })
                        .collect::<Vec<_>>(),
                    begin: workouts::workout_id::begin_href(cx, plan.workout.id),
                )
            }
            if next_up == NextUp::AfterAdHoc && !others.is_empty() {
                note("Your last Session was ad hoc, so nothing is next up.")
            }
            if !others.is_empty() {
                section(
                    title: if suggested_id.is_some() { "Or begin" } else { "Begin a Workout" },
                    <form method="post">
                        link_list(
                            for workout in others {
                                choice_row(
                                    attrs: attributes! {
                                        formaction=(workouts::workout_id::begin_href(cx, workout.id))
                                    },
                                    label: workout.name,
                                )
                            }
                        )
                    </form>
                )
            }
            <form method="post" action=(href!(sessions::start_empty_session).resolve(cx))>
                stack(
                    button(
                        variant: if suggested_id.is_some() { ButtonVariant::Outline } else { ButtonVariant::Primary },
                        size: ButtonSize::Lg,
                        attrs: attributes! { type="submit" },
                        "Start an empty Session"
                    )
                    note("Add exercises as you go. You can press Start when you get to the gym.")
                )
            </form>
            if let Some(last) = last {
                section(
                    title: "Last Session",
                    link_list(
                        link_row(
                            href: sessions::session_id::session_href(cx, last.session.id),
                            detail: vec![
                                local_time::progress(&last, now),
                                format!("{} sets", last.filled_in),
                            ],
                            label: last.session.name,
                        )
                    )
                )
            }
        )
    })
}
