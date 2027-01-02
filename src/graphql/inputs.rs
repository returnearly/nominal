use async_graphql::{ID, InputObject, MaybeUndefined};
use serde_json::{Map, Value};

use super::enums::{
    BodyEncoding, DnsQueryType, HttpMethod, IncidentImpact, IncidentStatus, IpFamily, MonitorType,
    NotificationChannelType, ScheduledReportCadence, ScheduledReportScope, ScheduledReportType, StartTls,
    StatusPageTheme,
};
use super::scalars::DateTime;
use super::types::{uuid, uuids};
use crate::actions::{
    AlertPolicyInput, IncidentInput, IncidentUpdateInput, MaintenanceWindowInput, MonitorInput,
    NotificationChannelInput, ScheduledReportInput, StatusPageInput, StatusPageListingInput,
};

/// `Undefined` keeps the current value, `null` clears it.
fn presence<T, U>(value: MaybeUndefined<T>, map: impl FnOnce(T) -> U) -> Option<Option<U>> {
    match value {
        MaybeUndefined::Undefined => None,
        MaybeUndefined::Null => Some(None),
        MaybeUndefined::Value(value) => Some(Some(map(value))),
    }
}

#[derive(InputObject)]
pub struct KeyValueInput {
    pub key: String,
    pub value: String,
}

macro_rules! monitor_input {
    ($name:ident, $doc:literal, { $($required:tt)* }) => {
        #[doc = $doc]
        #[derive(InputObject)]
        pub struct $name {
            $($required)*
            pub description: MaybeUndefined<String>,
            pub tags: MaybeUndefined<Vec<String>>,
            pub interval_seconds: Option<i32>,
            pub timeout_seconds: Option<i32>,
            pub ip_family: Option<IpFamily>,
            pub method: Option<HttpMethod>,
            pub request_headers: Option<Vec<KeyValueInput>>,
            pub request_body: Option<String>,
            pub request_body_encoding: Option<BodyEncoding>,
            pub dns_query_name: Option<String>,
            pub dns_query_type: Option<DnsQueryType>,
            pub heartbeat_slug: MaybeUndefined<String>,
            pub heartbeat_slug_enabled: Option<bool>,
            pub heartbeat_grace_seconds: Option<i32>,
            pub follow_redirects: Option<bool>,
            pub verify_tls: Option<bool>,
            pub starttls: Option<StartTls>,
            pub proxy_url: Option<String>,
            pub retention_days: Option<i32>,
            pub conditions: MaybeUndefined<Vec<String>>,
            pub probe_ids: MaybeUndefined<Vec<ID>>,
        }

        impl $name {
            fn shared(self, input: MonitorInput) -> MonitorInput {
                MonitorInput {
                    description: presence(self.description, |description| description),
                    tags: presence(self.tags, |tags| tags),
                    interval_seconds: self.interval_seconds,
                    timeout_seconds: self.timeout_seconds,
                    ip_family: self.ip_family.map(Into::into),
                    method: self.method.map(Into::into),
                    request_headers: self
                        .request_headers
                        .map(|pairs| pairs.into_iter().map(|pair| (pair.key, pair.value)).collect()),
                    request_body: self.request_body,
                    request_body_encoding: self.request_body_encoding.map(Into::into),
                    heartbeat_grace_seconds: self.heartbeat_grace_seconds,
                    starttls: self.starttls.map(Into::into),
                    dns_query_name: self.dns_query_name,
                    dns_query_type: self.dns_query_type.map(Into::into),
                    heartbeat_slug: presence(self.heartbeat_slug, |slug| slug),
                    heartbeat_slug_enabled: self.heartbeat_slug_enabled,
                    follow_redirects: self.follow_redirects,
                    verify_tls: self.verify_tls,
                    proxy_url: self.proxy_url,
                    retention_days: self.retention_days,
                    conditions: presence(self.conditions, |conditions| conditions),
                    probe_ids: presence(self.probe_ids, |ids| uuids(&ids)),
                    ..input
                }
            }
        }
    };
}

monitor_input!(CreateMonitorInput, "A new monitor.", {
    pub name: String,
    #[graphql(name = "type")]
    pub monitor_type: MonitorType,
    #[graphql(default_with = "Some(true)")]
    pub enabled: Option<bool>,
    pub target: String,
});

monitor_input!(UpdateMonitorInput, "Changes to a monitor; omitted fields keep their values.", {
    pub name: Option<String>,
    #[graphql(name = "type")]
    pub monitor_type: Option<MonitorType>,
    pub enabled: Option<bool>,
    pub target: Option<String>,
});

impl From<CreateMonitorInput> for MonitorInput {
    fn from(input: CreateMonitorInput) -> Self {
        let base = MonitorInput {
            name: Some(input.name.clone()),
            monitor_type: Some(input.monitor_type.into()),
            enabled: input.enabled,
            target: Some(input.target.clone()),
            ..MonitorInput::default()
        };

        input.shared(base)
    }
}

impl From<UpdateMonitorInput> for MonitorInput {
    fn from(input: UpdateMonitorInput) -> Self {
        let base = MonitorInput {
            name: input.name.clone(),
            monitor_type: input.monitor_type.map(Into::into),
            enabled: input.enabled,
            target: input.target.clone(),
            ..MonitorInput::default()
        };

        input.shared(base)
    }
}

/// Changes to when a channel hears about a monitor; omitted fields keep their values.
#[derive(InputObject)]
pub struct UpdateAlertPolicyInput {
    pub failure_threshold: Option<i32>,
    pub success_threshold: Option<i32>,
    pub send_on_resolved: Option<bool>,
    pub reminder_interval_seconds: MaybeUndefined<i32>,
}

impl From<UpdateAlertPolicyInput> for AlertPolicyInput {
    fn from(input: UpdateAlertPolicyInput) -> Self {
        Self {
            failure_threshold: input.failure_threshold,
            success_threshold: input.success_threshold,
            send_on_resolved: input.send_on_resolved,
            reminder_interval_seconds: presence(input.reminder_interval_seconds, |seconds| seconds),
        }
    }
}

#[derive(InputObject, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MailNotificationChannelInput {
    pub to: String,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption: Option<String>,
    pub from_address: Option<String>,
    pub from_name: Option<String>,
}

#[derive(InputObject, serde::Serialize)]
pub struct SlackNotificationChannelInput {
    pub webhook_url: String,
}

#[derive(InputObject, serde::Serialize)]
pub struct MicrosoftTeamsNotificationChannelInput {
    pub webhook_url: String,
}

#[derive(InputObject, serde::Serialize)]
pub struct DiscordNotificationChannelInput {
    pub webhook_url: String,
}

#[derive(InputObject, serde::Serialize)]
pub struct WebhookNotificationChannelInput {
    pub url: String,
}

#[derive(InputObject, serde::Serialize)]
pub struct PagerdutyNotificationChannelInput {
    pub routing_key: String,
}

fn settings(input: &impl serde::Serialize) -> Map<String, Value> {
    match serde_json::to_value(input) {
        Ok(Value::Object(map)) => map.into_iter().filter(|(_, value)| !value.is_null()).collect(),
        _ => Map::new(),
    }
}

macro_rules! channel_input {
    ($name:ident, $doc:literal, { $($required:tt)* }) => {
        #[doc = $doc]
        #[derive(InputObject)]
        pub struct $name {
            $($required)*
            pub mail: Option<MailNotificationChannelInput>,
            pub slack: Option<SlackNotificationChannelInput>,
            pub microsoft_teams: Option<MicrosoftTeamsNotificationChannelInput>,
            pub discord: Option<DiscordNotificationChannelInput>,
            pub webhook: Option<WebhookNotificationChannelInput>,
            pub pagerduty: Option<PagerdutyNotificationChannelInput>,
        }

        impl $name {
            fn typed(&self) -> Vec<(&'static str, Map<String, Value>)> {
                let mut typed = Vec::new();

                if let Some(input) = &self.mail {
                    typed.push(("mail", settings(input)));
                }

                if let Some(input) = &self.slack {
                    typed.push(("slack", settings(input)));
                }

                if let Some(input) = &self.microsoft_teams {
                    typed.push(("microsoftTeams", settings(input)));
                }

                if let Some(input) = &self.discord {
                    typed.push(("discord", settings(input)));
                }

                if let Some(input) = &self.webhook {
                    typed.push(("webhook", settings(input)));
                }

                if let Some(input) = &self.pagerduty {
                    typed.push(("pagerduty", settings(input)));
                }

                typed
            }
        }
    };
}

channel_input!(CreateNotificationChannelInput, "A new notification channel.", {
    pub name: String,
    #[graphql(name = "type")]
    pub channel_type: NotificationChannelType,
    #[graphql(default_with = "MaybeUndefined::Value(0)")]
    pub minimum_open_seconds: MaybeUndefined<i32>,
});

channel_input!(UpdateNotificationChannelInput, "Changes to a notification channel.", {
    pub name: Option<String>,
    #[graphql(name = "type")]
    pub channel_type: Option<NotificationChannelType>,
    pub minimum_open_seconds: MaybeUndefined<i32>,
});

fn minimum_open_seconds(value: &MaybeUndefined<i32>) -> Option<i64> {
    match value {
        MaybeUndefined::Undefined => None,
        MaybeUndefined::Null => Some(0),
        MaybeUndefined::Value(seconds) => Some(i64::from(*seconds)),
    }
}

impl From<CreateNotificationChannelInput> for NotificationChannelInput {
    fn from(input: CreateNotificationChannelInput) -> Self {
        Self {
            typed: input.typed(),
            minimum_open_seconds: minimum_open_seconds(&input.minimum_open_seconds),
            name: Some(input.name),
            channel_type: Some(input.channel_type.into()),
            config: None,
        }
    }
}

impl From<UpdateNotificationChannelInput> for NotificationChannelInput {
    fn from(input: UpdateNotificationChannelInput) -> Self {
        Self {
            typed: input.typed(),
            minimum_open_seconds: minimum_open_seconds(&input.minimum_open_seconds),
            name: input.name,
            channel_type: input.channel_type.map(Into::into),
            config: None,
        }
    }
}

macro_rules! maintenance_input {
    ($name:ident, $doc:literal, { $($required:tt)* }) => {
        #[doc = $doc]
        #[derive(InputObject)]
        pub struct $name {
            $($required)*
            pub message: MaybeUndefined<String>,
            pub starts_at: Option<DateTime>,
            pub ends_at: MaybeUndefined<DateTime>,
            pub applies_to_all: Option<bool>,
            pub monitor_ids: Option<Vec<ID>>,
        }

        impl From<$name> for MaintenanceWindowInput {
            fn from(input: $name) -> Self {
                Self {
                    title: input.title.into(),
                    message: presence(input.message, |message| message),
                    starts_at: input.starts_at.map(|at| at.0),
                    ends_at: presence(input.ends_at, |at| at.0),
                    applies_to_all: input.applies_to_all,
                    monitor_ids: input.monitor_ids.map(|ids| uuids(&ids)),
                }
            }
        }
    };
}

maintenance_input!(CreateMaintenanceWindowInput, "A new maintenance window.", {
    pub title: String,
});

maintenance_input!(UpdateMaintenanceWindowInput, "Changes to a maintenance window.", {
    pub title: Option<String>,
});

macro_rules! scheduled_report_input {
    ($name:ident, $doc:literal, { $($fields:tt)* }) => {
        #[doc = $doc]
        #[derive(InputObject)]
        pub struct $name {
            $($fields)*
            pub send_time: Option<String>,
            pub weekday: Option<i32>,
            pub day_of_month: Option<i32>,
            pub tags: MaybeUndefined<Vec<String>>,
            pub monitor_ids: Option<Vec<ID>>,
        }

        impl From<$name> for ScheduledReportInput {
            fn from(input: $name) -> Self {
                Self {
                    name: input.name.into(),
                    enabled: input.enabled,
                    report_type: input.report_type.map(Into::into),
                    cadence: input.cadence.map(Into::into),
                    send_time: input.send_time,
                    weekday: input.weekday,
                    day_of_month: input.day_of_month,
                    scope: input.scope.map(Into::into),
                    tags: presence(input.tags, |tags| tags),
                    recipients: input.recipients.into(),
                    monitor_ids: input.monitor_ids.map(|ids| uuids(&ids)),
                }
            }
        }
    };
}

scheduled_report_input!(CreateScheduledReportInput, "A new scheduled report.", {
    pub name: String,
    #[graphql(default_with = "Some(true)")]
    pub enabled: Option<bool>,
    #[graphql(name = "type", default_with = "Some(ScheduledReportType::Uptime)")]
    pub report_type: Option<ScheduledReportType>,
    #[graphql(default_with = "Some(ScheduledReportCadence::Weekly)")]
    pub cadence: Option<ScheduledReportCadence>,
    #[graphql(default_with = "Some(ScheduledReportScope::All)")]
    pub scope: Option<ScheduledReportScope>,
    pub recipients: Vec<String>,
});

scheduled_report_input!(UpdateScheduledReportInput, "Changes to a scheduled report.", {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    #[graphql(name = "type")]
    pub report_type: Option<ScheduledReportType>,
    pub cadence: Option<ScheduledReportCadence>,
    pub scope: Option<ScheduledReportScope>,
    pub recipients: Option<Vec<String>>,
});

#[derive(InputObject)]
pub struct StatusPageMonitorInput {
    pub monitor_id: ID,
    pub public_name: Option<String>,
}

macro_rules! status_page_input {
    ($name:ident, $doc:literal, { $($fields:tt)* }) => {
        #[doc = $doc]
        #[derive(InputObject)]
        pub struct $name {
            $($fields)*
            pub custom_domain: MaybeUndefined<String>,
            pub headline: Option<String>,
            pub description: Option<String>,
            pub logo_url: Option<String>,
            pub favicon_url: Option<String>,
            pub footer_text: Option<String>,
            pub custom_css: Option<String>,
            pub show_check_details: Option<bool>,
            pub show_tags: Option<bool>,
            pub show_maintenance_details: Option<bool>,
            pub password: MaybeUndefined<String>,
            pub refresh_seconds: Option<i32>,
            pub monitor_ids: MaybeUndefined<Vec<ID>>,
            pub monitors: MaybeUndefined<Vec<StatusPageMonitorInput>>,
        }

        impl From<$name> for StatusPageInput {
            fn from(input: $name) -> Self {
                let listings = match (input.monitors, input.monitor_ids) {
                    (MaybeUndefined::Value(monitors), _) => Some(
                        monitors
                            .into_iter()
                            .filter_map(|monitor| {
                                Some(StatusPageListingInput {
                                    monitor_id: uuid(&monitor.monitor_id)?,
                                    public_name: monitor.public_name,
                                })
                            })
                            .collect(),
                    ),
                    (MaybeUndefined::Null, _) => Some(Vec::new()),
                    (MaybeUndefined::Undefined, MaybeUndefined::Value(ids)) => Some(
                        uuids(&ids)
                            .into_iter()
                            .map(|monitor_id| StatusPageListingInput {
                                monitor_id,
                                public_name: None,
                            })
                            .collect(),
                    ),
                    (MaybeUndefined::Undefined, MaybeUndefined::Null) => Some(Vec::new()),
                    (MaybeUndefined::Undefined, MaybeUndefined::Undefined) => None,
                };

                Self {
                    name: input.name.into(),
                    slug: input.slug.into(),
                    custom_domain: presence(input.custom_domain, |domain| domain),
                    headline: input.headline,
                    description: input.description,
                    logo_url: input.logo_url,
                    favicon_url: input.favicon_url,
                    footer_text: input.footer_text,
                    custom_css: input.custom_css,
                    theme: input.theme.map(Into::into),
                    published: input.published,
                    show_targets: input.show_targets,
                    show_check_details: input.show_check_details,
                    show_tags: input.show_tags,
                    show_maintenance_details: input.show_maintenance_details,
                    password: presence(input.password, |password| password),
                    refresh_seconds: input.refresh_seconds,
                    listings,
                }
            }
        }
    };
}

status_page_input!(CreateStatusPageInput, "A new status page.", {
    pub name: String,
    pub slug: String,
    #[graphql(default_with = "Some(StatusPageTheme::Dark)")]
    pub theme: Option<StatusPageTheme>,
    #[graphql(default_with = "Some(false)")]
    pub published: Option<bool>,
    #[graphql(default_with = "Some(false)")]
    pub show_targets: Option<bool>,
});

status_page_input!(UpdateStatusPageInput, "Changes to a status page.", {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub theme: Option<StatusPageTheme>,
    pub published: Option<bool>,
    pub show_targets: Option<bool>,
});

#[derive(InputObject)]
pub struct CreateIncidentInput {
    pub status_page_id: ID,
    pub title: String,
    #[graphql(default_with = "Some(IncidentStatus::Investigating)")]
    pub status: Option<IncidentStatus>,
    #[graphql(default_with = "Some(IncidentImpact::Minor)")]
    pub impact: Option<IncidentImpact>,
    pub message: Option<String>,
    pub started_at: Option<DateTime>,
    pub resolved_at: MaybeUndefined<DateTime>,
    pub monitor_ids: Option<Vec<ID>>,
}

impl From<CreateIncidentInput> for IncidentInput {
    fn from(input: CreateIncidentInput) -> Self {
        Self {
            status_page_id: uuid(&input.status_page_id),
            title: Some(input.title),
            status: input.status.map(Into::into),
            impact: input.impact.map(Into::into),
            message: input.message,
            started_at: input.started_at.map(|at| at.0),
            resolved_at: presence(input.resolved_at, |at| at.0),
            monitor_ids: input.monitor_ids.map(|ids| uuids(&ids)),
        }
    }
}

#[derive(InputObject)]
pub struct UpdateIncidentInput {
    pub title: Option<String>,
    pub status: Option<IncidentStatus>,
    pub impact: Option<IncidentImpact>,
    pub started_at: Option<DateTime>,
    pub resolved_at: MaybeUndefined<DateTime>,
    pub monitor_ids: Option<Vec<ID>>,
}

impl From<UpdateIncidentInput> for IncidentInput {
    fn from(input: UpdateIncidentInput) -> Self {
        Self {
            status_page_id: None,
            title: input.title,
            status: input.status.map(Into::into),
            impact: input.impact.map(Into::into),
            message: None,
            started_at: input.started_at.map(|at| at.0),
            resolved_at: presence(input.resolved_at, |at| at.0),
            monitor_ids: input.monitor_ids.map(|ids| uuids(&ids)),
        }
    }
}

#[derive(InputObject)]
pub struct AddIncidentUpdateInput {
    pub status: Option<IncidentStatus>,
    pub message: String,
    pub posted_at: Option<DateTime>,
}

impl From<AddIncidentUpdateInput> for IncidentUpdateInput {
    fn from(input: AddIncidentUpdateInput) -> Self {
        Self {
            status: input.status.map(Into::into),
            message: input.message,
            posted_at: input.posted_at.map(|at| at.0),
        }
    }
}
