pub mod auth;
pub mod channels;
pub mod history;
pub mod incidents;
mod list;
pub mod maintenance;
pub mod monitors;
pub mod probes;
pub mod scheduled_reports;
pub mod settings;
pub mod status_pages;
pub mod users;

use std::collections::BTreeSet;

use laravel::broadcast::Channel;
use laravel::inertia::{self, Prop};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::config::Nominal;
use crate::enums::InterfaceAuth;
use crate::events::{CheckCompleted, MonitorStatusUpdated};
use crate::models::{Monitor, User};

pub const PER_PAGE: u64 = 25;

#[derive(Serialize)]
pub struct SharedUser {
    pub id: i64,
    pub name: String,
    pub email: String,
}

impl From<&User> for SharedUser {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
        }
    }
}

pub fn nominal_config() -> Nominal {
    laravel::config().section::<Nominal>().clone()
}

pub fn interface_auth() -> InterfaceAuth {
    nominal_config().interface_auth
}

pub fn api_managed() -> bool {
    laravel::config().section::<Nominal>().api_managed
}

/// Monitors and notification channels belong to the API when `NOMINAL_API_MANAGED` is on.
fn ensure_writable() -> laravel::Result<()> {
    laravel::abort_if(api_managed(), 403)
}

#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    value: String,
    label: String,
}

impl Choice {
    fn new(value: impl ToString, label: impl Into<String>) -> Self {
        Self {
            value: value.to_string(),
            label: label.into(),
        }
    }
}

fn choices<T: Copy>(
    items: impl IntoIterator<Item = T>,
    value: impl Fn(T) -> &'static str,
    label: impl Fn(T) -> &'static str,
) -> Vec<Choice> {
    items
        .into_iter()
        .map(|item| Choice::new(value(item), label(item)))
        .collect()
}

async fn monitor_choices() -> laravel::Result<Vec<Choice>> {
    Ok(Monitor::query()
        .filter(Monitor::not_deleted())
        .order_by(Monitor::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|monitor| Choice::new(monitor.id, monitor.name))
        .collect())
}

async fn all_tags() -> laravel::Result<Vec<String>> {
    let tags = Monitor::query()
        .filter(Monitor::not_deleted() & Monitor::tags.is_not_null())
        .pluck(Monitor::tags)
        .await?;

    Ok(tags
        .into_iter()
        .flatten()
        .flat_map(|tags| tags.0)
        .filter(|tag| !tag.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}

/// Keeps the IDs of monitors that exist and aren't deleted.
async fn known_monitors(ids: Vec<Uuid>) -> laravel::Result<Vec<Uuid>> {
    if ids.is_empty() {
        return Ok(ids);
    }

    Monitor::query()
        .filter(Monitor::not_deleted() & Monitor::id.is_in(ids))
        .pluck(Monitor::id)
        .await
}

#[derive(Serialize)]
struct Toast {
    kind: &'static str,
    message: String,
}

fn toast(message: impl Into<String>, redirect: Redirect) -> laravel::Result<Redirect> {
    inertia::flash(
        "toast",
        Toast {
            kind: "success",
            message: message.into(),
        },
    )?;

    Ok(redirect)
}

fn toast_error(message: impl Into<String>, redirect: Redirect) -> laravel::Result<Redirect> {
    inertia::flash(
        "toast",
        Toast {
            kind: "error",
            message: message.into(),
        },
    )?;

    Ok(redirect)
}

fn invalid(field: &str, message: impl Into<String>) -> laravel::Error {
    InvalidInput::new().with(field, message).into()
}

/// Actions name some fields in camelCase for GraphQL; admin forms use snake_case.
trait FormErrors<T> {
    fn for_form(self) -> laravel::Result<T>;
}

impl<T> FormErrors<T> for laravel::Result<T> {
    fn for_form(self) -> laravel::Result<T> {
        self.map_err(|error| {
            let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
                return error;
            };

            let mut renamed = InvalidInput::new();
            for (field, messages) in invalid.errors() {
                let field = snake_case(field);
                if renamed.errors().contains_key(&field) {
                    continue;
                }
                for message in messages {
                    renamed.add(field.clone(), message.clone());
                }
            }

            renamed.into()
        })
    }
}

fn snake_case(field: &str) -> String {
    let mut name = String::with_capacity(field.len() + 2);
    for character in field.chars() {
        if character.is_ascii_uppercase() {
            name.push('_');
            name.push(character.to_ascii_lowercase());
        } else {
            name.push(character);
        }
    }

    name
}

/// A prop that refreshes when checks finish or statuses change on `channel`.
fn live(value: impl Serialize, channel: &str) -> laravel::Result<Prop> {
    let channel = Channel::private(channel)?;

    Ok(
        inertia::live(value, inertia::on_channel::<CheckCompleted>(channel.clone()))
            .live(inertia::on_channel::<MonitorStatusUpdated>(channel))
            .throttle(3.seconds()),
    )
}
