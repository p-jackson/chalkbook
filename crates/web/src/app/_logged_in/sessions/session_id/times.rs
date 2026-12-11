use db::sessions::TimesChanged;
use domain::{
    model::LocalDateTime,
    session::{self, Log, Status},
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Form,
        error::{not_found, see_other},
        href, page,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::text_field::text_field,
    components::button::{ButtonSize, button},
    layout::stack::stack,
};

use super::{editing_href, parent, requested_finished_log, session_id, tab};
use crate::{auth::require_user, pool, shell::shell};

const ENTER_A_TIME: &str = "Enter a date and time";
const END_BEFORE_START: &str = "The end can\u{2019}t be before the start";

#[derive(Clone, Deserialize)]
struct TimesForm {
    started: String,
    ended: String,
}

#[derive(Default)]
struct TimesErrors {
    started: Option<String>,
    ended: Option<String>,
}

#[page]
pub(crate) async fn times_page(cx: &Cx) -> Result<impl View> {
    let log = requested_finished_log(cx).await?;
    let form = match log.session.status {
        Status::Finished { started, ended } => TimesForm {
            started: session::datetime_input(started),
            ended: session::datetime_input(ended),
        },
        Status::NotStarted | Status::InProgress { .. } => return Err(not_found().into()),
    };
    Ok(view! { times_screen(log: log, form: form, errors: TimesErrors::default()) })
}

#[page(POST)]
async fn change_times(cx: &Cx, Form(form): Form<TimesForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let log = requested_finished_log(cx).await?;
    let errors = match parse(&form) {
        Err(errors) => errors,
        Ok((started, ended)) => {
            let mut tx = db::write_tx(pool(cx)).await?;
            let changed =
                db::sessions::set_times(&mut tx, user, log.session.id, started, ended).await?;
            tx.commit().await?;
            match changed {
                TimesChanged::Saved => {
                    return Err(see_other(editing_href(cx, log.session.id)).into());
                }
                TimesChanged::EndBeforeStart => TimesErrors {
                    ended: Some(END_BEFORE_START.to_owned()),
                    ..TimesErrors::default()
                },
                TimesChanged::NotFound => return Err(not_found().into()),
            }
        }
    };
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        times_screen(log: log, form: form, errors: errors)
    })
}

fn parse(form: &TimesForm) -> Result<(LocalDateTime, LocalDateTime), TimesErrors> {
    let started = session::parse_datetime_input(&form.started);
    let ended = session::parse_datetime_input(&form.ended);
    match (started, ended) {
        (Some(started), Some(ended)) => Ok((started, ended)),
        (started, ended) => Err(TimesErrors {
            started: started.is_none().then(|| ENTER_A_TIME.to_owned()),
            ended: ended.is_none().then(|| ENTER_A_TIME.to_owned()),
        }),
    }
}

#[component]
async fn times_screen(
    cx: &Cx,
    log: Log,
    form: TimesForm,
    errors: TimesErrors,
) -> Result<impl View> {
    let action = href!(change_times, session_id: log.session.id.get()).resolve(cx);
    Ok(view! {
        shell(
            title: "Times",
            tab: tab(&log),
            parent: Some(parent(cx, &log)),
            <form method="post" action=(action)>
                stack(
                    text_field(
                        label: "Started",
                        error: errors.started,
                        attrs: attributes! { name="started" type="datetime-local" value=(form.started) },
                    )
                    text_field(
                        label: "Ended",
                        error: errors.ended,
                        attrs: attributes! { name="ended" type="datetime-local" value=(form.ended) },
                    )
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Save")
                )
            </form>
        )
    })
}
