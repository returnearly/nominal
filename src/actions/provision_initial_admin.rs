use laravel::model::create;

use crate::models::User;

pub const INITIAL_ADMIN_EMAIL: &str = "admin@nominal.local";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminLogin {
    pub email: String,
    pub password: String,
}

/// Creates the first admin login with a random password, or returns `None` once any user exists.
pub async fn provision_initial_admin() -> laravel::Result<Option<AdminLogin>> {
    if User::query().exists().await? {
        return Ok(None);
    }

    let password = laravel::str::random(24);

    create!(User {
        name: "Nominal Admin",
        email: INITIAL_ADMIN_EMAIL,
        password: password.as_str(),
    })
    .await?;

    Ok(Some(AdminLogin {
        email: INITIAL_ADMIN_EMAIL.into(),
        password,
    }))
}
