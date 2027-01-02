use laravel::config::{Env, Section};

/// Optional Sentry reporting. It stays off until a DSN is set.
#[derive(Debug, Clone, Section)]
pub struct Sentry {
    /// `SENTRY_LARAVEL_DSN`, the name the PHP app used, or `SENTRY_DSN`.
    #[env(with = dsn_from_env)]
    pub dsn: Option<String>,
    #[env(with = environment_from_env)]
    pub environment: String,
    #[env("SENTRY_RELEASE")]
    pub release: Option<String>,
    #[env(with = sample_rate_from_env)]
    pub sample_rate: f32,
    /// Tracing stays off until this is set.
    #[env(with = traces_sample_rate_from_env)]
    pub traces_sample_rate: Option<f32>,
    #[env("SENTRY_SEND_DEFAULT_PII", default = false)]
    pub send_default_pii: bool,
}

fn filled(env: &Env, name: &str) -> Option<String> {
    env.get::<String>(name)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn rate(env: &Env, name: &str) -> Option<f32> {
    filled(env, name)?
        .parse::<f32>()
        .ok()
        .filter(|rate| rate.is_finite())
        .map(|rate| rate.clamp(0.0, 1.0))
}

fn dsn_from_env(env: &Env) -> Option<String> {
    filled(env, "SENTRY_LARAVEL_DSN").or_else(|| filled(env, "SENTRY_DSN"))
}

fn environment_from_env(env: &Env) -> Option<String> {
    Some(
        filled(env, "SENTRY_ENVIRONMENT")
            .or_else(|| filled(env, "APP_ENV"))
            .unwrap_or_else(|| "production".into()),
    )
}

fn sample_rate_from_env(env: &Env) -> Option<f32> {
    Some(rate(env, "SENTRY_SAMPLE_RATE").unwrap_or(1.0))
}

fn traces_sample_rate_from_env(env: &Env) -> Option<f32> {
    rate(env, "SENTRY_TRACES_SAMPLE_RATE")
}

/// Where browsers reach Reverb, when that differs from the address the app publishes to.
#[derive(Debug, Clone, Section)]
pub struct ReverbClient {
    #[env(with = reverb_host_from_env)]
    pub host: Option<String>,
    #[env(with = reverb_port_from_env)]
    pub port: Option<u16>,
    #[env(with = reverb_scheme_from_env)]
    pub scheme: Option<String>,
}

fn reverb_client(env: &Env, name: &str) -> Option<String> {
    filled(env, &format!("REVERB_CLIENT_{name}")).or_else(|| filled(env, &format!("VITE_REVERB_{name}")))
}

fn reverb_host_from_env(env: &Env) -> Option<String> {
    reverb_client(env, "HOST")
}

fn reverb_port_from_env(env: &Env) -> Option<u16> {
    reverb_client(env, "PORT")?.parse().ok()
}

fn reverb_scheme_from_env(env: &Env) -> Option<String> {
    reverb_client(env, "SCHEME")
}
