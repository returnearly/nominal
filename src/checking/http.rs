use rustls::ClientConfig;

use super::tls::client_config;

/// The most of a response body that checks read. The rest is ignored.
pub const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

/// A reqwest builder on the same TLS roots and verification rules as the other transports.
pub(crate) fn http_client(verify: bool) -> reqwest::ClientBuilder {
    reqwest::Client::builder().tls_backend_preconfigured(ClientConfig::clone(&client_config(verify)))
}

/// Reads up to [`MAX_BODY_BYTES`] of a response body.
pub(crate) async fn read_body(mut response: reqwest::Response) -> reqwest::Result<Vec<u8>> {
    let mut body = Vec::new();

    while body.len() < MAX_BODY_BYTES
        && let Some(chunk) = response.chunk().await?
    {
        let room = MAX_BODY_BYTES - body.len();
        body.extend_from_slice(&chunk[..chunk.len().min(room)]);
    }

    Ok(body)
}
