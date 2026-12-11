use domain::{
    model::LocalDateTime,
    session::{self, Status, Summary},
};
use topcoat::{
    context::Cx,
    cookie::{Cookies as _, cookies},
};
use ui::document::UTC_OFFSET_COOKIE;

use crate::auth::clock;

pub(crate) fn local_now(cx: &Cx) -> LocalDateTime {
    let offset = cookies(cx)
        .get(UTC_OFFSET_COOKIE)
        .map(|cookie| cookie.value().to_owned());
    session::local_now(clock(cx).now(), offset.as_deref())
}

pub(crate) fn sets_done(summary: &Summary) -> String {
    format!("{}/{} sets", summary.filled_in, summary.sets)
}

pub(crate) fn progress(summary: &Summary, now: LocalDateTime) -> String {
    match summary.session.status {
        Status::NotStarted => "Not started".to_owned(),
        Status::InProgress { started } => {
            format!(
                "{} · {}",
                session::elapsed(started, now),
                sets_done(summary)
            )
        }
        Status::Finished { started, ended } => format!(
            "{} · {}–{}",
            session::day(started),
            session::time_of_day(started),
            session::time_of_day(ended),
        ),
    }
}
