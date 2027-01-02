use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::{create as insert, update as change};
use laravel::prelude::*;

use super::{PER_PAGE, interface_auth, toast};
use crate::enums::InterfaceAuth;
use crate::models::{PersonalAccessToken, User};

pub async fn index() -> laravel::Result<Page> {
    let users = User::query()
        .order_by(User::name.asc())
        .order_by(User::id.asc())
        .paginate(PER_PAGE)
        .await?;

    Ok(inertia::render("Users/Index", props! { users }))
}

pub async fn create() -> Page {
    inertia::render("Users/Form", props! { user => None::<User> })
}

pub async fn edit(user: User) -> Page {
    inertia::render("Users/Form", props! { user })
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(password, confirmed)]
    password: Option<Password>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route))]
    email: String,
    #[validate(password, confirmed)]
    password: Option<Password>,
}

pub async fn store(Valid(form): Valid<StoreUser>) -> laravel::Result<Redirect> {
    let password = match form.password {
        Some(password) => password,
        None if interface_auth() == InterfaceAuth::Login => {
            return Err(super::invalid("password", "The password field is required."));
        }
        None => laravel::str::random(32).into(),
    };

    insert!(User {
        name: form.name,
        email: form.email,
        password,
    })
    .await?;

    toast("User created.", redirect!(index))
}

pub async fn update(auth: Auth<User>, mut user: User, Valid(form): Valid<UpdateUser>) -> laravel::Result<Redirect> {
    change!(user {
        name: form.name,
        email: form.email,
    })
    .await?;

    if let Some(password) = form.password {
        if auth.id().await? == Some(user.id) {
            auth.update_password(&password).await?;
        } else {
            change!(user { password }).await?;
        }
    }

    toast("User saved.", redirect!(index))
}

pub async fn destroy(Authenticated(current): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    laravel::abort_if(current.id == user.id, 403)?;

    laravel::db::transaction(async |_| {
        PersonalAccessToken::query()
            .filter(
                PersonalAccessToken::tokenable_type.eq(PersonalAccessToken::USER_TYPE)
                    & PersonalAccessToken::tokenable_id.eq(user.id),
            )
            .delete()
            .await?;
        user.delete().await?;

        Ok(())
    })
    .await?;

    toast("User deleted.", redirect!(index))
}
