use serde_json::Value;

/// Everything a probe observed, exposed to conditions through placeholders like `[STATUS]` and `[BODY]`.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckContext {
    pub status: Option<i64>,
    pub response_time_ms: Option<i64>,
    pub ip: Option<String>,
    pub connected: bool,
    pub certificate_expiration_seconds: Option<i64>,
    pub domain_expiration_seconds: Option<i64>,
    pub body: Value,
    pub raw_body: Option<String>,
    pub body_path_existed: bool,
    pub dns_rcode: Option<String>,
    pub redirect_url: Option<String>,
}

impl Default for CheckContext {
    fn default() -> Self {
        Self {
            status: None,
            response_time_ms: None,
            ip: None,
            connected: false,
            certificate_expiration_seconds: None,
            domain_expiration_seconds: None,
            body: Value::Null,
            raw_body: None,
            body_path_existed: true,
            dns_rcode: None,
            redirect_url: None,
        }
    }
}

impl CheckContext {
    /// Decode a raw response body as JSON, falling back to the raw string like the PHP checks do.
    pub fn decode_body(raw: Option<&str>) -> Value {
        match raw {
            None | Some("") => Value::Null,
            Some(raw) => serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string())),
        }
    }
}
