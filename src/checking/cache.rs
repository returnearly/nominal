use std::time::Duration;

use laravel::context::Context;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Read from the application cache, treating a missing app context or store failure as a miss.
pub(crate) async fn get<T: DeserializeOwned>(key: &str) -> Option<T> {
    Context::current()?;

    laravel::cache::get(key).await.ok().flatten()
}

/// Write to the application cache when running inside the app; caching is best-effort for lookups.
pub(crate) async fn put(key: &str, value: impl Serialize, ttl: Duration) {
    if Context::current().is_some() {
        let _ = laravel::cache::put(key, value, ttl).await;
    }
}
