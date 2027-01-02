use laravel::prelude::*;

use crate::graphql;
use crate::models::User;

/// `POST /graphql`, authenticated with a Sanctum personal access token. Like Lighthouse's
/// `@guard`, a missing or invalid token still answers `200` with an `errors` entry, which the
/// Terraform provider relies on.
pub async fn store(user: Option<Authenticated<User>>, request: Request) -> laravel::Result<Response> {
    let Some(Authenticated(user)) = user else {
        return Ok(Json(graphql::unauthenticated()).into_response());
    };

    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();

    let batch = match serde_json::from_slice::<async_graphql::BatchRequest>(body) {
        Ok(batch) => batch,
        Err(error) => {
            let errors = serde_json::json!({ "errors": [{ "message": format!("Invalid GraphQL request: {error}") }] });

            return Ok(Json(errors).with_status(400).into_response());
        }
    };

    let response = match batch {
        async_graphql::BatchRequest::Single(request) => serde_json::to_value(graphql::execute(request, user).await)?,
        async_graphql::BatchRequest::Batch(requests) if requests.len() > graphql::MAX_BATCH => {
            let message = format!("A batch may hold at most {} operations.", graphql::MAX_BATCH);

            return Ok(Json(serde_json::json!({ "errors": [{ "message": message }] }))
                .with_status(400)
                .into_response());
        }
        async_graphql::BatchRequest::Batch(requests) => {
            let mut responses = Vec::with_capacity(requests.len());

            for request in requests {
                responses.push(graphql::execute(request, user.clone()).await);
            }

            serde_json::to_value(responses)?
        }
    };

    Ok(Json(response).into_response())
}
