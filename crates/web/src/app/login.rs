use domain::login_attempts::TooManyAttempts;
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::see_other, href, page, query_params},
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{password_field::password_field, text_field::text_field},
    components::{
        alert::{AlertVariant, alert},
        button::{ButtonSize, button},
    },
    layout::{Gap, screen::screen, stack::stack},
    text::{note, text_link},
};

use crate::{
    app::signup,
    auth::{self, LoginOutcome},
};

const INCORRECT: &str = "Email or password is incorrect";

#[query_params]
struct LoginQuery {
    next: Option<String>,
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
    next: Option<String>,
}

#[page]
pub(crate) async fn login_page(cx: &Cx) -> Result<impl View> {
    let next = query_params::<LoginQuery>(cx)
        .ok()
        .and_then(|query| query.next.as_deref())
        .and_then(auth::local_path)
        .map(str::to_owned);
    Ok(view! {
        login_screen(email: String::new(), next: next, error: None)
    })
}

#[page(POST)]
async fn log_in(cx: &Cx, Form(form): Form<LoginForm>) -> Result<impl View> {
    let next = form
        .next
        .as_deref()
        .and_then(auth::local_path)
        .map(str::to_owned);
    let (status, error) = match auth::attempt_login(cx, &form.email, &form.password).await? {
        LoginOutcome::LoggedIn => {
            let target = next.unwrap_or_else(|| href!(crate::app::_logged_in::home).resolve(cx));
            return Err(see_other(target).into());
        }
        LoginOutcome::Incorrect => (StatusCode::UNPROCESSABLE_ENTITY, INCORRECT.to_owned()),
        LoginOutcome::Refused(refused) => {
            (StatusCode::TOO_MANY_REQUESTS, too_many_attempts(refused))
        }
    };
    Ok(view! {
        (status)
        login_screen(email: form.email.trim().to_owned(), next: next, error: Some(error))
    })
}

fn too_many_attempts(refused: TooManyAttempts) -> String {
    match refused.retry_in_minutes {
        1 => "Too many attempts, try again in 1 minute".to_owned(),
        minutes => format!("Too many attempts, try again in {minutes} minutes"),
    }
}

#[component]
async fn login_screen(
    cx: &Cx,
    email: String,
    next: Option<String>,
    error: Option<String>,
) -> Result<impl View> {
    Ok(view! {
        screen(
            title: "Log in",
            <form method="post" action=(href!(log_in)) novalidate=(true)>
                stack(
                    gap: Gap::Lg,
                    if let Some(error) = error {
                        alert(variant: AlertVariant::Destructive, attrs: attributes! { role="alert" }, (error))
                    }
                    text_field(
                        label: "Email",
                        attrs: attributes! {
                            name="email"
                            type="email"
                            value=(email)
                            autocomplete="username"
                            autocapitalize="none"
                            spellcheck="false"
                        },
                    )
                    password_field(
                        label: "Password",
                        attrs: attributes! { name="password" autocomplete="current-password" },
                    )
                    if let Some(next) = next {
                        <input type="hidden" name="next" value=(next)>
                    }
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Log in")
                )
            </form>
            stack(
                gap: Gap::Sm,
                note("Forgot your password? Contact the admin to reset it.")
                note(
                    "Have an invite? "
                    text_link(attrs: attributes! { href=(href!(signup::signup_page)) }, "Sign up")
                )
            )
        )
    })
}
