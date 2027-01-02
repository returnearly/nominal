use laravel::config::{Env, Section};

use crate::checking::ProxyConfig;
use crate::enums::InterfaceAuth;

/// Nominal's own settings: how people reach the admin, where this process probes from, and the
/// outbound proxy for checks and webhooks.
#[derive(Debug, Clone, Section)]
pub struct Nominal {
    /// How humans reach the admin. GraphQL always uses Sanctum tokens.
    #[env(with = interface_auth_from_env)]
    pub interface_auth: InterfaceAuth,
    /// When set, the admin can't create, edit, or delete monitors or notification channels, so
    /// Terraform owns them through GraphQL.
    #[env("NOMINAL_API_MANAGED", default = false)]
    pub api_managed: bool,
    #[env("PROBE_REGION", default = "local")]
    pub probe_region: String,
    #[env("INTERFACE_OPERATOR_EMAIL", default = "operator@nominal.local")]
    pub operator_email: String,
    #[env("INTERFACE_OPERATOR_NAME", default = "Operator")]
    pub operator_name: String,
    /// A PEM bundle of extra certificate authorities that checks trust.
    #[env("NOMINAL_CA_BUNDLE")]
    pub ca_bundle: Option<String>,
    /// A bearer token for `/metrics`. API tokens work as well.
    #[env("NOMINAL_METRICS_TOKEN")]
    pub metrics_token: Option<String>,
    /// Serves `/metrics` without a token.
    #[env("NOMINAL_METRICS_PUBLIC", default = false)]
    pub metrics_public: bool,
    #[env(with = proxy_from_env)]
    pub proxy: ProxyConfig,
    /// Addresses or networks whose `X-Forwarded-*` headers are believed.
    #[env(with = trusted_proxies_from_env)]
    pub trusted_proxies: Vec<String>,
}

impl Nominal {
    pub const METRICS_PREFIX: &str = "nominal_";
}

/// Cloudflare Access settings for `INTERFACE_AUTH=cloudflare`.
#[derive(Debug, Clone, Section)]
pub struct CloudflareAccess {
    /// Defaults to on when `INTERFACE_AUTH=cloudflare`; there is no environment-name bypass.
    #[env(with = cloudflare_enabled_from_env)]
    pub enabled: bool,
    #[env("CLOUDFLARE_TEAM_DOMAIN", default = "https://returnearly.cloudflareaccess.com")]
    pub team_domain: String,
    /// The admin application's AUD tag. Nobody authenticates until it is set.
    #[env("CLOUDFLARE_ADMIN_AUD")]
    pub audience: Option<String>,
    #[env("CLOUDFLARE_ADMIN_ENABLED", default = true)]
    pub admin_enabled: bool,
    #[env("CLOUDFLARE_ZERO_TRUST_CLOCK_LEEWAY", default = 30)]
    pub clock_leeway: u64,
    #[env("CLOUDFLARE_ZERO_TRUST_JWKS_CACHE_TTL", default = 3600)]
    pub jwks_cache_ttl: u64,
}

impl CloudflareAccess {
    pub const HEADER: &str = "cf-access-jwt-assertion";

    pub fn certs_url(&self) -> String {
        format!("{}/cdn-cgi/access/certs", self.issuer())
    }

    pub fn issuer(&self) -> String {
        let domain = self.team_domain.trim().trim_end_matches('/');

        if domain.starts_with("https://") || domain.starts_with("http://") {
            domain.to_string()
        } else {
            format!("https://{domain}")
        }
    }
}

fn interface_auth_from_env(env: &Env) -> Option<InterfaceAuth> {
    Some(InterfaceAuth::from_config(
        env.get::<String>("INTERFACE_AUTH").as_deref(),
    ))
}

fn cloudflare_enabled_from_env(env: &Env) -> Option<bool> {
    env.get("CLOUDFLARE_ZERO_TRUST_ENABLED")
        .or_else(|| Some(interface_auth_from_env(env)? == InterfaceAuth::Cloudflare))
}

fn proxy_from_env(env: &Env) -> Option<ProxyConfig> {
    let first = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| env.get::<String>(name).filter(|value| !value.trim().is_empty()))
            .map(|value| value.trim().to_string())
    };

    Some(ProxyConfig {
        url: first(&["NOMINAL_PROXY_URL"]),
        http: first(&["HTTP_PROXY", "http_proxy"]),
        https: first(&["HTTPS_PROXY", "https_proxy"]),
        all: first(&["ALL_PROXY", "all_proxy", "SOCKS_PROXY", "socks_proxy"]),
        no: first(&["NO_PROXY", "no_proxy"])
            .map(|hosts| {
                hosts
                    .split(',')
                    .map(str::trim)
                    .filter(|host| !host.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Loopback, private, and shared address space, where reverse proxies and Railway's edge
/// (`100.64.0.0/10`) connect from.
const PRIVATE_NETWORKS: [&str; 8] = [
    "127.0.0.0/8",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "100.64.0.0/10",
    "::1/128",
    "fc00::/7",
    "fe80::/10",
];

/// `TRUSTED_PROXIES` is a comma-separated list, `*` for any caller, or `none`.
fn trusted_proxies_from_env(env: &Env) -> Option<Vec<String>> {
    let configured = env.get::<String>("TRUSTED_PROXIES").unwrap_or_default();

    Some(match configured.trim() {
        "" => PRIVATE_NETWORKS.map(String::from).to_vec(),
        "none" => Vec::new(),
        list => list
            .split(',')
            .map(str::trim)
            .filter(|proxy| !proxy.is_empty())
            .map(String::from)
            .collect(),
    })
}
