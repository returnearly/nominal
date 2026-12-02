use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NotificationChannelType {
    Mail,
    Slack,
    MicrosoftTeams,
    Discord,
    Webhook,
    Pagerduty,
    #[serde(rename = "web_push")]
    Browser,
}

impl NotificationChannelType {
    pub const ALL: [Self; 7] = [
        Self::Mail,
        Self::Slack,
        Self::MicrosoftTeams,
        Self::Discord,
        Self::Webhook,
        Self::Pagerduty,
        Self::Browser,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mail => "mail",
            Self::Slack => "slack",
            Self::MicrosoftTeams => "microsoft_teams",
            Self::Discord => "discord",
            Self::Webhook => "webhook",
            Self::Pagerduty => "pagerduty",
            Self::Browser => "web_push",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mail => "Email",
            Self::Slack => "Slack",
            Self::MicrosoftTeams => "Microsoft Teams",
            Self::Discord => "Discord",
            Self::Webhook => "Webhook",
            Self::Pagerduty => "PagerDuty",
            Self::Browser => "Browser",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Mail | Self::MicrosoftTeams => "info",
            Self::Slack | Self::Discord => "purple",
            Self::Webhook => "gray",
            Self::Pagerduty => "warning",
            Self::Browser => "success",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Down,
    Recovered,
    Reminder,
}

impl AlertKind {
    pub const ALL: [Self; 3] = [Self::Down, Self::Recovered, Self::Reminder];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Recovered => "recovered",
            Self::Reminder => "reminder",
        }
    }
}
