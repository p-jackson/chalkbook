use std::{
    net::IpAddr,
    sync::{Mutex, MutexGuard, PoisonError},
};

use domain::{
    account::Email,
    login_attempts::{Attempt, Client, LoginAttempts, TooManyAttempts},
};
use topcoat::{context::Cx, router::request::headers};

const CLIENT_IP_SET_BY_FLY: &str = "fly-client-ip";

#[derive(Default)]
pub(crate) struct LoginLimiter(Mutex<LoginAttempts>);

impl LoginLimiter {
    pub(super) fn begin(&self, cx: &Cx, email: Option<Email>) -> Result<Attempt, TooManyAttempts> {
        let now = super::clock(cx).now();
        self.attempts().begin(email, client(cx), now)
    }

    pub(super) fn succeeded(&self, attempt: Attempt) {
        self.attempts().succeeded(attempt);
    }

    fn attempts(&self) -> MutexGuard<'_, LoginAttempts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn client(cx: &Cx) -> Option<Client> {
    let address: IpAddr = headers(cx)
        .get(CLIENT_IP_SET_BY_FLY)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Client::from(address))
}
