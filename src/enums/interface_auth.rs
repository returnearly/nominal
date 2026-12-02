use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceAuth {
    None,
    #[default]
    Login,
    Cloudflare,
}

impl InterfaceAuth {
    pub const ALL: [Self; 3] = [Self::None, Self::Login, Self::Cloudflare];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Login => "login",
            Self::Cloudflare => "cloudflare",
        }
    }

    /// Unknown or missing values fall back to the login screen...
    pub fn from_config(value: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|auth| Some(auth.as_str()) == value)
            .unwrap_or(Self::Login)
    }
}
