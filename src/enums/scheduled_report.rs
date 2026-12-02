use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledReportCadence {
    Daily,
    Weekly,
    Monthly,
}

impl ScheduledReportCadence {
    pub const ALL: [Self; 3] = [Self::Daily, Self::Weekly, Self::Monthly];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Daily => "info",
            Self::Weekly => "success",
            Self::Monthly => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledReportScope {
    All,
    Monitors,
    Tags,
}

impl ScheduledReportScope {
    pub const ALL: [Self; 3] = [Self::All, Self::Monitors, Self::Tags];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Monitors => "monitors",
            Self::Tags => "tags",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All monitors",
            Self::Monitors => "Selected monitors",
            Self::Tags => "Tags",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledReportType {
    Uptime,
}

impl ScheduledReportType {
    pub const ALL: [Self; 1] = [Self::Uptime];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uptime => "uptime",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Uptime => "Uptime",
        }
    }
}
