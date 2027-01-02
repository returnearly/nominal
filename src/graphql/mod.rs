//! The GraphQL API at `POST /graphql`, matching the schema the PHP app served with Lighthouse so
//! the Terraform provider keeps working. Every operation needs a Sanctum personal access token.

mod enums;
mod inputs;
mod loaders;
mod mutation;
mod query;
mod scalars;
mod types;

use std::sync::OnceLock;

use async_graphql::{EmptySubscription, ErrorExtensions, Schema};
use laravel::validation::InvalidInput;

use crate::models::User;

pub use mutation::Mutation;
pub use query::Query;
pub use scalars::DateTime;

pub type NominalSchema = Schema<Query, Mutation, EmptySubscription>;

/// Deep enough for the standard introspection query, which nests 13 levels.
pub const MAX_DEPTH: usize = 15;
/// Each selected field costs one.
pub const MAX_COMPLEXITY: usize = 5_000;
/// The most operations one batched request may carry.
pub const MAX_BATCH: usize = 50;

pub fn schema() -> &'static NominalSchema {
    static SCHEMA: OnceLock<NominalSchema> = OnceLock::new();

    SCHEMA.get_or_init(|| {
        Schema::build(Query, Mutation, EmptySubscription)
            .limit_depth(MAX_DEPTH)
            .limit_complexity(MAX_COMPLEXITY)
            .finish()
    })
}

/// The SDL the schema prints, for comparing against `graphql/schema.graphql`.
pub fn sdl() -> String {
    schema().sdl()
}

pub async fn execute(request: async_graphql::Request, user: User) -> async_graphql::Response {
    schema()
        .execute(request.data(user).data(loaders::Loaders::default()))
        .await
}

/// Lighthouse's `@guard` failure: still HTTP 200, with the error in `errors`.
pub fn unauthenticated() -> serde_json::Value {
    serde_json::json!({
        "errors": [{
            "message": "Unauthenticated.",
            "extensions": { "category": "authentication" },
        }],
        "data": null,
    })
}

/// Converts the app's errors into GraphQL errors the way Lighthouse rendered them: validation
/// errors carry Laravel's summary message and the messages by field, client errors keep their
/// message, and server errors are reported and hidden.
pub(crate) trait Resolve<T> {
    fn resolve(self) -> async_graphql::Result<T>;
}

impl<T> Resolve<T> for laravel::Result<T> {
    fn resolve(self) -> async_graphql::Result<T> {
        self.map_err(graphql_error)
    }
}

fn graphql_error(error: laravel::Error) -> async_graphql::Error {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        let errors = invalid.errors().clone();
        let validation = serde_json::to_value(&errors).unwrap_or_default();

        return async_graphql::Error::new(validation_summary(invalid)).extend_with(|_, extensions| {
            extensions.set("category", "validation");

            if let Ok(validation) = async_graphql::Value::from_json(validation) {
                extensions.set("validation", validation);
            }
        });
    }

    if error.status().is_client_error() {
        return async_graphql::Error::new(error.to_string());
    }

    laravel::report(error);

    async_graphql::Error::new("Internal server error")
}

/// Laravel's `ValidationException` message: the first message, then how many others there are.
fn validation_summary(invalid: &InvalidInput) -> String {
    let mut messages = invalid.errors().values().flatten();
    let first = messages
        .next()
        .cloned()
        .unwrap_or_else(|| "The given data was invalid.".into());
    let others = messages.count();

    match others {
        0 => first,
        1 => format!("{first} (and 1 more error)"),
        others => format!("{first} (and {others} more errors)"),
    }
}

fn id(uuid: laravel::str::Uuid) -> async_graphql::ID {
    async_graphql::ID(uuid.to_string())
}
