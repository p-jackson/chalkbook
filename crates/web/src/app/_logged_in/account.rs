use domain::account::PASSWORD_MIN_CHARS;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::see_other, href, page, query_params},
    view::{View, attributes, component, view},
};
use ui::{
    blocks::password_field::password_field,
    components::{
        alert::alert,
        button::{ButtonVariant, button},
    },
    layout::{Gap, section::section, stack::stack},
    shell::Tab,
};

use crate::{
    app::{_logged_in::home, logout},
    auth::{self, require_user},
    pool,
    shell::{Parent, shell},
};

const CURRENT_PASSWORD_INCORRECT: &str = "Current password is incorrect";
const PASSWORD_CHANGED: &str = "Password changed. Any other browsers have been logged out.";

#[query_params]
#[derive(Serialize)]
struct AccountQuery {
    password_changed: Option<bool>,
}

#[derive(Deserialize)]
struct ChangePasswordForm {
    current_password: String,
    new_password: String,
}

#[derive(Default)]
struct Errors {
    current_password: Option<&'static str>,
    new_password: Option<String>,
}

#[page]
pub(crate) async fn account_page(cx: &Cx) -> Result<impl View> {
    let password_changed =
        query_params::<AccountQuery>(cx).is_ok_and(|query| query.password_changed == Some(true));
    Ok(view! {
        account_screen(password_changed: password_changed, errors: Errors::default())
    })
}

#[page(POST)]
async fn change_password(cx: &Cx, Form(form): Form<ChangePasswordForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let current_is_right = auth::is_current_password(cx, user, form.current_password).await?;
    let errors = Errors {
        current_password: (!current_is_right).then_some(CURRENT_PASSWORD_INCORRECT),
        new_password: auth::new_password_error(&form.new_password),
    };
    if current_is_right && errors.new_password.is_none() {
        auth::change_password(cx, user, form.new_password).await?;
        let changed = href!(account_page).query(AccountQuery {
            password_changed: Some(true),
        });
        return Err(see_other(changed.resolve(cx)).into());
    }
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        account_screen(password_changed: false, errors: errors)
    })
}

#[component]
async fn account_screen(cx: &Cx, password_changed: bool, errors: Errors) -> Result<impl View> {
    let user = require_user(cx).await?;
    let email = db::users::email(pool(cx), user).await?.unwrap_or_default();
    let parent = Parent {
        href: href!(home).resolve(cx),
        title: "Today".to_owned(),
    };
    Ok(view! {
        shell(
            title: "Account",
            tab: Tab::Today,
            parent: Some(parent),
            if password_changed {
                alert(attrs: attributes! { role="status" }, (PASSWORD_CHANGED))
            }
            section(title: "Email", <p>(&email)</p>)
            section(
                title: "Change password",
                <form method="post" action=(href!(change_password)) novalidate=(true)>
                    stack(
                        gap: Gap::Lg,
                        <input type="text" autocomplete="username" value=(&email) readonly=(true) hidden=(true)>
                        password_field(
                            label: "Current password",
                            error: errors.current_password.map(str::to_owned),
                            attrs: attributes! { name="current_password" autocomplete="current-password" },
                        )
                        password_field(
                            label: "New password",
                            description: Some(format!("At least {PASSWORD_MIN_CHARS} characters.")),
                            error: errors.new_password,
                            attrs: attributes! { name="new_password" autocomplete="new-password" },
                        )
                        button(attrs: attributes! { type="submit" }, "Change password")
                    )
                </form>
            )
            <form method="post" action=(href!(logout::log_out))>
                stack(
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! { type="submit" },
                        "Log out"
                    )
                )
            </form>
        )
    })
}
