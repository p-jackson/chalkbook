use db::{WriteTx, exercises::NewExercise};
use domain::{
    exercise::{self, ExerciseName},
    model::{ExerciseId, UserId},
};
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{bad_request, not_found},
        query_params,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{
        choice_row::{ChoiceKind, choice_row},
        link_list::link_list,
        search_form::search_form,
    },
    layout::{Gap, stack::stack},
    text::note,
};

use crate::{auth::require_user, pool};

#[query_params]
#[derive(Serialize)]
pub(crate) struct PickerQuery {
    q: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct PickForm {
    exercise: Option<i64>,
    create: Option<String>,
    unarchive: Option<i64>,
}

pub(crate) enum Picked {
    Exercise(ExerciseId),
    SearchAgain(PickerQuery),
}

pub(crate) async fn pick(tx: &mut WriteTx, user: UserId, form: PickForm) -> Result<Picked> {
    if let Some(id) = form.exercise {
        return Ok(Picked::Exercise(ExerciseId::new(id)));
    }
    if let Some(id) = form.unarchive.map(ExerciseId::new) {
        return if db::exercises::unarchive(tx, user, id).await? {
            Ok(Picked::Exercise(id))
        } else {
            Err(not_found().into())
        };
    }
    let typed = form
        .create
        .ok_or_else(|| bad_request("pick, create or unarchive an Exercise"))?;
    let Ok(name) = ExerciseName::parse(&typed) else {
        return Ok(Picked::SearchAgain(PickerQuery { q: Some(typed) }));
    };
    Ok(match db::exercises::create(tx, user, &name, None).await? {
        NewExercise::Created(id) => Picked::Exercise(id),
        NewExercise::NameTaken(holder) if holder.archived => Picked::SearchAgain(PickerQuery {
            q: Some(holder.name),
        }),
        NewExercise::NameTaken(holder) => Picked::Exercise(holder.id),
    })
}

#[component]
pub(crate) async fn exercise_picker(cx: &Cx, search: String, pick: String) -> Result<impl View> {
    let user = require_user(cx).await?;
    let query = query_params::<PickerQuery>(cx)
        .ok()
        .and_then(|query| query.q.clone())
        .unwrap_or_default();
    let active = db::exercises::active(pool(cx), user).await?;
    let archived = db::exercises::archived(pool(cx), user).await?;

    let typed = ExerciseName::parse(&query).ok();
    let is_typed = |name: &str| {
        typed
            .as_ref()
            .is_some_and(|typed| typed.as_str().eq_ignore_ascii_case(name))
    };
    let taken = active.iter().any(|exercise| is_typed(&exercise.name));
    let unarchive = archived
        .into_iter()
        .find(|exercise| is_typed(&exercise.name));
    let create = typed.filter(|_| !taken && unarchive.is_none());
    let found = exercise::search(active, &query);
    let nothing = found.is_empty() && unarchive.is_none() && create.is_none();
    Ok(view! {
        search_form(label: "Search or create", action: search, query: query)
        if nothing {
            note("No Exercises to show. Type a name to search or to create one.")
        } else {
            <form method="post" action=(pick)>
                stack(
                    gap: Gap::Sm,
                    link_list(
                        for exercise in found {
                            choice_row(
                                label: exercise.name,
                                attrs: attributes! { name="exercise" value=(exercise.id.get()) },
                            )
                        }
                        if let Some(exercise) = unarchive {
                            choice_row(
                                label: format!("Unarchive \u{201c}{}\u{201d}", exercise.name),
                                kind: ChoiceKind::Add,
                                attrs: attributes! { name="unarchive" value=(exercise.id.get()) },
                            )
                        }
                        if let Some(name) = create {
                            choice_row(
                                label: format!("Create \u{201c}{}\u{201d}", name.as_str()),
                                kind: ChoiceKind::Add,
                                attrs: attributes! { name="create" value=(name.as_str()) },
                            )
                        }
                    )
                )
            </form>
        }
    })
}
