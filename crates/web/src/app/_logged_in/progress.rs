use std::collections::BTreeMap;

use domain::{
    exercise::Exercise,
    history,
    model::{ExerciseId, LocalDateTime},
    session::{self, Set},
};
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, component, view},
};
use ui::{
    blocks::{
        empty_state::empty_state,
        link_list::{LinkRowKind, link_list, link_row},
    },
    layout::section::section,
    shell::Tab,
};

use crate::{
    app::_logged_in::exercises::{exercise_id::exercise_href, new},
    auth::require_user,
    local_time, pool,
    shell::shell,
};

#[page]
pub(crate) async fn progress_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let active = db::exercises::active(pool(cx), user).await?;
    let archived = db::exercises::archived(pool(cx), user).await?;
    let done = Done {
        last: db::history::last_done(pool(cx), user).await?,
        candidates: db::history::all_best_candidates(pool(cx), user).await?,
        now: local_time::local_now(cx),
    };
    Ok(view! {
        shell(
            title: "Progress",
            tab: Tab::Progress,
            if active.is_empty() {
                empty_state(
                    title: "No Exercises yet",
                    description: "Add the Exercises you do, and each one's progress shows up here.",
                )
            }
            section(
                title: "Exercises",
                link_list(
                    link_row(
                        label: "New Exercise",
                        href: href!(new::new_exercise_page).resolve(cx),
                        kind: LinkRowKind::Add,
                    )
                    exercise_rows(exercises: active, done: done.clone())
                )
            )
            if !archived.is_empty() {
                section(title: "Archived", link_list(exercise_rows(exercises: archived, done: done.clone())))
            }
        )
    })
}

#[derive(Clone)]
struct Done {
    last: BTreeMap<ExerciseId, LocalDateTime>,
    candidates: BTreeMap<ExerciseId, Vec<Set>>,
    now: LocalDateTime,
}

impl Done {
    fn detail(&self, exercise: ExerciseId) -> Vec<String> {
        let last = self
            .last
            .get(&exercise)
            .map(|at| format!("Last done {}", session::short_date(*at, self.now)));
        let best = self
            .candidates
            .get(&exercise)
            .and_then(|sets| history::best(sets, None))
            .map(|best| format!("Best {}", history::describe_best(&best)));
        [last, best].into_iter().flatten().collect()
    }
}

#[component]
async fn exercise_rows(cx: &Cx, exercises: Vec<Exercise>, done: Done) -> Result<impl View> {
    Ok(view! {
        for exercise in exercises {
            link_row(
                detail: done.detail(exercise.id),
                label: exercise.name,
                href: exercise_href(cx, exercise.id),
            )
        }
    })
}
