use async_graphql::Enum;

use crate::enums;

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "MonitorType", remote = "enums::MonitorType", rename_items = "PascalCase")]
pub enum MonitorType {
    Http,
    #[graphql(name = "GraphQL")]
    GraphQl,
    Ping,
    Tcp,
    Dns,
    Tls,
    Heartbeat,
    Udp,
    WebSocket,
    Mysql,
    Redis,
    Postgres,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "DnsQueryType", remote = "enums::DnsQueryType", rename_items = "UPPERCASE")]
pub enum DnsQueryType {
    A,
    Aaaa,
    Cname,
    Mx,
    Ns,
    Ptr,
    Srv,
    Txt,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "MonitorStatus", remote = "enums::MonitorStatus", rename_items = "PascalCase")]
pub enum MonitorStatus {
    Pending,
    Up,
    Down,
    Paused,
    Maintenance,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "IpFamily", remote = "enums::IpFamily", rename_items = "PascalCase")]
pub enum IpFamily {
    Ipv4,
    Ipv6,
    Any,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "StartTls", remote = "enums::StartTls", rename_items = "PascalCase")]
pub enum StartTls {
    Auto,
    None,
    Postgres,
    Smtp,
    Imap,
    Pop3,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "BodyEncoding", remote = "enums::BodyEncoding", rename_items = "PascalCase")]
pub enum BodyEncoding {
    Text,
    Hex,
    Base64,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(name = "HttpMethod", remote = "enums::HttpMethod", rename_items = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "NotificationChannelType",
    remote = "enums::NotificationChannelType",
    rename_items = "PascalCase"
)]
pub enum NotificationChannelType {
    Mail,
    Slack,
    MicrosoftTeams,
    Discord,
    Webhook,
    Pagerduty,
    Browser,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "AggregateGranularity",
    remote = "enums::AggregateGranularity",
    rename_items = "PascalCase"
)]
pub enum AggregateGranularity {
    Hour,
    Day,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "ScheduledReportType",
    remote = "enums::ScheduledReportType",
    rename_items = "PascalCase"
)]
pub enum ScheduledReportType {
    Uptime,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "ScheduledReportCadence",
    remote = "enums::ScheduledReportCadence",
    rename_items = "PascalCase"
)]
pub enum ScheduledReportCadence {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "ScheduledReportScope",
    remote = "enums::ScheduledReportScope",
    rename_items = "PascalCase"
)]
pub enum ScheduledReportScope {
    All,
    Monitors,
    Tags,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "StatusPageTheme",
    remote = "enums::StatusPageTheme",
    rename_items = "PascalCase"
)]
pub enum StatusPageTheme {
    Dark,
    Light,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "StatusPageHealth",
    remote = "enums::StatusPageHealth",
    rename_items = "PascalCase"
)]
pub enum StatusPageHealth {
    Operational,
    Degraded,
    PartialOutage,
    MajorOutage,
    Maintenance,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "IncidentStatus",
    remote = "enums::IncidentStatus",
    rename_items = "PascalCase"
)]
pub enum IncidentStatus {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
    Scheduled,
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
#[graphql(
    name = "IncidentImpact",
    remote = "enums::IncidentImpact",
    rename_items = "PascalCase"
)]
pub enum IncidentImpact {
    None,
    Minor,
    Major,
    Critical,
}
