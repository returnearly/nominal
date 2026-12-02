use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::enums::MonitorStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IncidentStatus {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
    Scheduled,
}

impl IncidentStatus {
    pub const ALL: [Self; 5] = [
        Self::Investigating,
        Self::Identified,
        Self::Monitoring,
        Self::Resolved,
        Self::Scheduled,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Investigating => "investigating",
            Self::Identified => "identified",
            Self::Monitoring => "monitoring",
            Self::Resolved => "resolved",
            Self::Scheduled => "scheduled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Investigating => "Investigating",
            Self::Identified => "Identified",
            Self::Monitoring => "Monitoring",
            Self::Resolved => "Resolved",
            Self::Scheduled => "Scheduled",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Investigating => "danger",
            Self::Identified => "warning",
            Self::Monitoring => "info",
            Self::Resolved => "success",
            Self::Scheduled => "purple",
        }
    }

    pub fn is_resolved(self) -> bool {
        self == Self::Resolved
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IncidentImpact {
    None,
    Minor,
    Major,
    Critical,
}

impl IncidentImpact {
    pub const ALL: [Self; 4] = [Self::None, Self::Minor, Self::Major, Self::Critical];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minor => "minor",
            Self::Major => "major",
            Self::Critical => "critical",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Minor => "Minor",
            Self::Major => "Major",
            Self::Critical => "Critical",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::None => "gray",
            Self::Minor => "warning",
            Self::Major | Self::Critical => "danger",
        }
    }

    /// Lower ranks are more severe...
    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::Major => 1,
            Self::Minor => 2,
            Self::None => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatusPageTheme {
    Dark,
    Light,
}

impl StatusPageTheme {
    pub const ALL: [Self; 2] = [Self::Dark, Self::Light];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatusPageHealth {
    Operational,
    Degraded,
    PartialOutage,
    MajorOutage,
    Maintenance,
}

impl StatusPageHealth {
    pub const ALL: [Self; 5] = [
        Self::Operational,
        Self::Degraded,
        Self::PartialOutage,
        Self::MajorOutage,
        Self::Maintenance,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Operational => "operational",
            Self::Degraded => "degraded",
            Self::PartialOutage => "partial_outage",
            Self::MajorOutage => "major_outage",
            Self::Maintenance => "maintenance",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Operational => "All systems operational",
            Self::Degraded => "Degraded performance",
            Self::PartialOutage => "Partial outage",
            Self::MajorOutage => "Major outage",
            Self::Maintenance => "Under maintenance",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Operational => "success",
            Self::Degraded | Self::PartialOutage => "warning",
            Self::MajorOutage => "danger",
            Self::Maintenance => "purple",
        }
    }

    /// The page's health from its enabled monitors' effective statuses and its incidents' active
    /// and maintenance flags with their impacts.
    pub fn from_statuses(monitors: &[MonitorStatus], incidents: &[(bool, bool, IncidentImpact)]) -> Self {
        let down = monitors.iter().filter(|status| **status == MonitorStatus::Down).count();
        let windows = monitors.iter().any(|status| *status == MonitorStatus::Maintenance);

        if !monitors.is_empty() && down == monitors.len() {
            return Self::MajorOutage;
        }

        if down > 0 {
            #[allow(clippy::cast_precision_loss)]
            let share = down as f64 / monitors.len().max(1) as f64;

            return if share >= 0.5 {
                Self::MajorOutage
            } else {
                Self::PartialOutage
            };
        }

        let worst = incidents
            .iter()
            .filter(|(active, _, _)| *active)
            .map(|(_, _, impact)| *impact)
            .min_by_key(|impact| impact.severity_rank());

        match worst {
            Some(IncidentImpact::Critical | IncidentImpact::Major) => return Self::MajorOutage,
            Some(IncidentImpact::Minor) => return Self::Degraded,
            _ => {}
        }

        if windows || incidents.iter().any(|(_, maintenance, _)| *maintenance) {
            return Self::Maintenance;
        }

        if worst.is_some() {
            return Self::Degraded;
        }

        Self::Operational
    }
}
