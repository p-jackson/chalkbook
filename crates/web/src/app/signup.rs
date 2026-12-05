//! `/signup?invite=<code>`: creating an account with an invite code, which
//! logs the new user in.

use domain::{
    account::{self, Email, EmailError, PASSWORD_MAX_CHARS, PASSWORD_MIN_CHARS, PasswordError},
    invite::InviteCode,
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::see_other, href, page, query_params},
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{password_field::password_field, text_field::text_field},
    components::button::{ButtonSize, button},
    layout::{Gap, screen::screen, stack::stack},
    text::{note, text_link},
};

use crate::{app::login, auth, pool};

const INVITE_INVALID: &str = "That invite code isn't valid";
const EMAIL_MALFORMED: &str = "Enter an email address like name@example.com";
const EMAIL_TOO_LONG: &str = "That email address is too long";
const EMAIL_TAKEN: &str = "That email is already registered";

#[query_params]
struct SignupQuery {
    invite: Option<String>,
}

#[derive(Deserialize)]
struct SignupForm {
    invite: String,
    email: String,
    password: String,
}

/// What the form shows: the values to keep and the error beside each field.
#[derive(Default)]
struct Errors {
    invite: Option<&'static str>,
    email: Option<&'static str>,
    password: Option<String>,
}

#[page]
pub(crate) async fn signup_page(cx: &Cx) -> Result<impl View> {
    let invite = query_params::<SignupQuery>(cx)
        .ok()
        .and_then(|query| query.invite.clone())
        .unwrap_or_default();
    Ok(view! {
        signup_screen(invite: invite, email: String::new(), errors: Errors::default())
    })
}

#[page(POST)]
async fn sign_up(cx: &Cx, Form(form): Form<SignupForm>) -> Result<impl View> {
    let invite = InviteCode::parse(&form.invite);
    let email = Email::parse(&form.email);
    let password = account::check_new_password(&form.password);
    // Checked now so a bad code shows beside any other error; it's checked
    // again when it's used up.
    let invite_usable = match &invite {
        Some(code) => db::invites::is_usable(pool(cx), &code.hash(), auth::clock(cx).now()).await?,
        None => false,
    };
    let mut errors = Errors {
        invite: (!invite_usable).then_some(INVITE_INVALID),
        email: email.as_ref().err().map(|error| match error {
            EmailError::Malformed => EMAIL_MALFORMED,
            EmailError::TooLong => EMAIL_TOO_LONG,
        }),
        password: password.err().map(|error| match error {
            PasswordError::TooShort => {
                format!("Password must be at least {PASSWORD_MIN_CHARS} characters")
            }
            PasswordError::TooLong => {
                format!("Password must be at most {PASSWORD_MAX_CHARS} characters")
            }
        }),
    };
    if let (Some(invite), true, Ok(email), None) =
        (&invite, invite_usable, &email, &errors.password)
    {
        match create_account(cx, invite, email, form.password).await? {
            Created::Yes(user) => {
                auth::log_in(cx, user).await?;
                return Err(see_other(href!(crate::app::_logged_in::home).resolve(cx)).into());
            }
            Created::InviteInvalid => errors.invite = Some(INVITE_INVALID),
            Created::EmailTaken => errors.email = Some(EMAIL_TAKEN),
        }
    }
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        signup_screen(
            invite: form.invite.trim().to_owned(),
            email: form.email.trim().to_owned(),
            errors: errors,
        )
    })
}

enum Created {
    Yes(domain::model::UserId),
    InviteInvalid,
    EmailTaken,
}

/// Creates the user and uses up the invite in one write transaction. The
/// invite is checked first, so only someone holding a valid one learns
/// whether an email is registered.
async fn create_account(
    cx: &Cx,
    invite: &InviteCode,
    email: &Email,
    password: String,
) -> Result<Created> {
    // Hashed before the transaction, so the write lock isn't held for it.
    let password_hash = auth::hash_password(password).await?;
    let now = auth::clock(cx).now();
    let mut tx = db::write_tx(pool(cx)).await?;
    let Some(found) = db::invites::find_usable(&mut tx, &invite.hash(), now).await? else {
        tx.rollback().await?;
        return Ok(Created::InviteInvalid);
    };
    let user = match db::users::create(&mut tx, email, &password_hash, now).await? {
        db::users::NewUser::Created(user) => user,
        db::users::NewUser::EmailTaken => {
            tx.rollback().await?;
            return Ok(Created::EmailTaken);
        }
    };
    if !db::invites::use_up(&mut tx, found, user, now).await? {
        tx.rollback().await?;
        return Ok(Created::InviteInvalid);
    }
    tx.commit().await?;
    Ok(Created::Yes(user))
}

#[component]
async fn signup_screen(
    cx: &Cx,
    invite: String,
    email: String,
    errors: Errors,
) -> Result<impl View> {
    Ok(view! {
        screen(
            title: "Sign up",
            <form method="post" action=(href!(sign_up)) novalidate=(true)>
                stack(
                    gap: Gap::Lg,
                    text_field(
                        label: "Invite code",
                        error: errors.invite.map(str::to_owned),
                        attrs: attributes! {
                            name="invite"
                            value=(invite)
                            autocomplete="off"
                            autocapitalize="characters"
                            autocorrect="off"
                            spellcheck="false"
                        },
                    )
                    text_field(
                        label: "Email",
                        error: errors.email.map(str::to_owned),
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
                        description: Some(format!("At least {PASSWORD_MIN_CHARS} characters.")),
                        error: errors.password,
                        attrs: attributes! { name="password" autocomplete="new-password" },
                    )
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Sign up")
                )
            </form>
            note(
                "Already have an account? "
                text_link(attrs: attributes! { href=(href!(login::login_page)) }, "Log in")
            )
        )
    })
}
