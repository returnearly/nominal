use async_graphql::{Context, ID, Object, Result, SimpleObject};
use laravel::str::Uuid;

use super::enums::{
    AggregateGranularity, BodyEncoding, DnsQueryType, HttpMethod, IncidentImpact, IncidentStatus, IpFamily,
    MonitorStatus, MonitorType, NotificationChannelType, ScheduledReportCadence, ScheduledReportScope,
    ScheduledReportType, StartTls, StatusPageHealth, StatusPageTheme,
};
use super::scalars::{DateTime, date};
use super::{id, loaders};
use crate::enums::{self, HeartbeatSignal};
use crate::models;
use crate::notifications::{FieldKind, channel_fields};

#[derive(SimpleObject)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

pub struct Probe(pub models::Probe);

#[Object(rename_fields = "snake_case")]
impl Probe {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn slug(&self) -> &str {
        &self.0.slug
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    async fn queue(&self) -> &str {
        &self.0.queue
    }

    async fn enabled(&self) -> bool {
        self.0.enabled
    }

    async fn is_default(&self) -> bool {
        self.0.is_default
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }
}

pub struct MonitorCondition(pub models::MonitorCondition);

#[Object]
impl MonitorCondition {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn expression(&self) -> &str {
        &self.0.expression
    }

    async fn sort(&self) -> i32 {
        self.0.sort
    }
}

pub struct CheckResult(pub models::CheckResult);

#[Object(rename_fields = "snake_case")]
impl CheckResult {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn success(&self) -> bool {
        self.0.success
    }

    async fn latency_ms(&self) -> Option<i32> {
        self.0.latency_ms
    }

    async fn http_status(&self) -> Option<i32> {
        self.0.http_status
    }

    async fn resolved_ip(&self) -> Option<&str> {
        self.0.resolved_ip.as_deref()
    }

    async fn certificate_expires_at(&self) -> Option<DateTime> {
        date(self.0.certificate_expires_at)
    }

    async fn domain_expires_at(&self) -> Option<DateTime> {
        date(self.0.domain_expires_at)
    }

    async fn message(&self) -> Option<&str> {
        self.0.message.as_deref()
    }

    /// PHP's `json_encode`, which escapes slashes.
    async fn condition_results(&self) -> Option<String> {
        let json = serde_json::to_string(self.0.condition_result_list()).unwrap_or_else(|_| "[]".into());

        Some(json.replace('/', "\\/"))
    }

    async fn checked_at(&self) -> Option<DateTime> {
        Some(self.0.checked_at.into())
    }

    async fn probe(&self, ctx: &Context<'_>) -> Result<Option<Probe>> {
        let Some(probe_id) = self.0.probe_id else {
            return Ok(None);
        };

        Ok(loaders::probe(ctx, probe_id).await?.map(Probe))
    }
}

pub struct CheckAggregate(pub models::CheckAggregate);

#[Object(rename_fields = "snake_case")]
impl CheckAggregate {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn probe_id(&self) -> Option<ID> {
        self.0.probe_id.map(id)
    }

    async fn period_start(&self) -> DateTime {
        self.0.period_start.into()
    }

    async fn granularity(&self) -> AggregateGranularity {
        self.0.granularity.into()
    }

    async fn up_count(&self) -> i32 {
        self.0.up_count
    }

    async fn down_count(&self) -> i32 {
        self.0.down_count
    }

    async fn avg_latency_ms(&self) -> Option<i32> {
        self.0.avg_latency_ms
    }
}

#[derive(SimpleObject)]
pub struct MonitorUptime {
    pub one_hour: Option<f64>,
    pub twenty_four_hours: Option<f64>,
    pub seven_days: Option<f64>,
    pub thirty_days: Option<f64>,
    pub ninety_days: Option<f64>,
}

pub struct Monitor(pub models::Monitor);

#[Object(rename_fields = "snake_case")]
impl Monitor {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    async fn description(&self) -> Option<&str> {
        self.0.description.as_deref()
    }

    async fn tags(&self) -> Vec<String> {
        self.0.tag_list().to_vec()
    }

    #[graphql(name = "type")]
    async fn monitor_type(&self) -> MonitorType {
        self.0.monitor_type.into()
    }

    async fn enabled(&self) -> bool {
        self.0.enabled
    }

    async fn interval_seconds(&self) -> i32 {
        self.0.interval_seconds
    }

    async fn timeout_seconds(&self) -> i32 {
        self.0.timeout_seconds
    }

    async fn ip_family(&self) -> IpFamily {
        self.0.ip_family.into()
    }

    async fn target(&self) -> &str {
        &self.0.target
    }

    async fn method(&self) -> Option<HttpMethod> {
        self.0.method.map(Into::into)
    }

    #[graphql(name = "requestHeaders")]
    async fn request_headers(&self) -> Vec<KeyValue> {
        self.0
            .headers()
            .into_iter()
            .map(|(key, value)| KeyValue { key, value })
            .collect()
    }

    async fn request_body(&self) -> Option<&str> {
        self.0.request_body.as_deref()
    }

    async fn request_body_encoding(&self) -> BodyEncoding {
        self.0.request_body_encoding.into()
    }

    async fn heartbeat_grace_seconds(&self) -> i32 {
        self.0.heartbeat_grace_seconds
    }

    async fn starttls(&self) -> StartTls {
        self.0.starttls.into()
    }

    async fn dns_query_name(&self) -> Option<&str> {
        self.0.dns_query_name.as_deref()
    }

    async fn dns_query_type(&self) -> Option<DnsQueryType> {
        self.0.dns_query_type.map(Into::into)
    }

    async fn heartbeat_token(&self) -> Option<&str> {
        self.0.heartbeat_token.as_deref()
    }

    async fn heartbeat_slug(&self) -> Option<&str> {
        self.0.heartbeat_slug.as_deref()
    }

    async fn heartbeat_slug_enabled(&self) -> bool {
        self.0.heartbeat_slug_enabled
    }

    #[graphql(name = "heartbeatUrl")]
    async fn heartbeat_url(&self) -> Option<String> {
        self.0.heartbeat_url(None)
    }

    #[graphql(name = "heartbeatStartUrl")]
    async fn heartbeat_start_url(&self) -> Option<String> {
        self.0.heartbeat_url(Some(HeartbeatSignal::Start))
    }

    #[graphql(name = "heartbeatFinishUrl")]
    async fn heartbeat_finish_url(&self) -> Option<String> {
        self.0.heartbeat_url(Some(HeartbeatSignal::Finish))
    }

    #[graphql(name = "heartbeatErrorUrl")]
    async fn heartbeat_error_url(&self) -> Option<String> {
        self.0.heartbeat_url(Some(HeartbeatSignal::Error))
    }

    #[graphql(name = "statusBadgeUrl")]
    async fn status_badge_url(&self) -> Option<String> {
        Some(self.0.badge_url("status", false, None))
    }

    #[graphql(name = "statusBadgeJsonUrl")]
    async fn status_badge_json_url(&self) -> Option<String> {
        Some(self.0.badge_url("status", true, None))
    }

    #[graphql(name = "uptimeBadgeUrl")]
    async fn uptime_badge_url(&self) -> Option<String> {
        Some(self.0.badge_url("uptime", false, Some("24h")))
    }

    #[graphql(name = "uptimeBadgeJsonUrl")]
    async fn uptime_badge_json_url(&self) -> Option<String> {
        Some(self.0.badge_url("uptime", true, Some("24h")))
    }

    #[graphql(name = "latencyBadgeUrl")]
    async fn latency_badge_url(&self) -> Option<String> {
        Some(self.0.badge_url("latency", false, Some("24h")))
    }

    #[graphql(name = "latencyBadgeJsonUrl")]
    async fn latency_badge_json_url(&self) -> Option<String> {
        Some(self.0.badge_url("latency", true, Some("24h")))
    }

    #[graphql(name = "badgeMarkdown")]
    async fn badge_markdown(&self) -> Option<String> {
        Some(self.0.badge_markdown())
    }

    async fn follow_redirects(&self) -> bool {
        self.0.follow_redirects
    }

    async fn verify_tls(&self) -> bool {
        self.0.verify_tls
    }

    async fn proxy_url(&self) -> Option<String> {
        self.0.proxy_url.as_deref().cloned().filter(|url| !url.is_empty())
    }

    async fn status(&self, ctx: &Context<'_>) -> Result<MonitorStatus> {
        let status = match loaders::active_window(ctx, self.0.id).await? {
            Some(_) => enums::MonitorStatus::Maintenance,
            None => self.0.status,
        };

        Ok(status.into())
    }

    async fn last_checked_at(&self) -> Option<DateTime> {
        date(self.0.last_checked_at)
    }

    async fn next_check_at(&self) -> Option<DateTime> {
        date(self.0.next_check_at)
    }

    async fn last_status_changed_at(&self) -> Option<DateTime> {
        date(self.0.last_status_changed_at)
    }

    async fn consecutive_successes(&self) -> i32 {
        self.0.consecutive_successes
    }

    async fn consecutive_failures(&self) -> i32 {
        self.0.consecutive_failures
    }

    async fn retention_days(&self) -> i32 {
        self.0.retention_days
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }

    async fn uptime(&self, ctx: &Context<'_>) -> Result<MonitorUptime> {
        let uptime = loaders::uptime(ctx, self.0.id).await?;

        Ok(MonitorUptime {
            one_hour: uptime.one_hour,
            twenty_four_hours: uptime.twenty_four_hours,
            seven_days: uptime.seven_days,
            thirty_days: uptime.thirty_days,
            ninety_days: uptime.ninety_days,
        })
    }

    async fn conditions(&self, ctx: &Context<'_>) -> Result<Vec<MonitorCondition>> {
        Ok(loaders::conditions(ctx, self.0.id)
            .await?
            .into_iter()
            .map(MonitorCondition)
            .collect())
    }

    async fn probes(&self, ctx: &Context<'_>) -> Result<Vec<Probe>> {
        Ok(loaders::probes(ctx, self.0.id).await?.into_iter().map(Probe).collect())
    }

    #[graphql(name = "notificationChannels")]
    async fn notification_channels(&self, ctx: &Context<'_>) -> Result<Vec<NotificationChannel>> {
        Ok(loaders::channels(ctx, self.0.id)
            .await?
            .into_iter()
            .map(NotificationChannel)
            .collect())
    }

    #[graphql(name = "alertPolicies")]
    async fn alert_policies(&self, ctx: &Context<'_>) -> Result<Vec<AlertPolicy>> {
        Ok(loaders::alert_policies(ctx, self.0.id)
            .await?
            .into_iter()
            .map(|(channel, policy)| AlertPolicy(channel, policy))
            .collect())
    }

    async fn checks(&self, ctx: &Context<'_>) -> Result<Vec<CheckResult>> {
        Ok(loaders::checks(ctx, self.0.id)
            .await?
            .into_iter()
            .map(CheckResult)
            .collect())
    }

    async fn aggregates(&self, ctx: &Context<'_>) -> Result<Vec<CheckAggregate>> {
        Ok(loaders::aggregates(ctx, self.0.id)
            .await?
            .into_iter()
            .map(CheckAggregate)
            .collect())
    }

    #[graphql(name = "activeMaintenanceWindow")]
    async fn active_maintenance_window(&self, ctx: &Context<'_>) -> Result<Option<MaintenanceWindow>> {
        Ok(loaders::active_window(ctx, self.0.id).await?.map(MaintenanceWindow))
    }
}

/// When one notification channel hears about one monitor.
pub struct AlertPolicy(pub models::NotificationChannel, pub models::MonitorNotificationChannel);

#[Object(rename_fields = "snake_case")]
impl AlertPolicy {
    async fn channel(&self) -> NotificationChannel {
        NotificationChannel(self.0.clone())
    }

    async fn failure_threshold(&self) -> i32 {
        self.1.failure_threshold
    }

    async fn success_threshold(&self) -> i32 {
        self.1.success_threshold
    }

    async fn send_on_resolved(&self) -> bool {
        self.1.send_on_resolved
    }

    async fn reminder_interval_seconds(&self) -> Option<i32> {
        self.1.reminder_interval_seconds
    }

    async fn triggered(&self) -> bool {
        self.1.triggered
    }
}

#[derive(SimpleObject)]
pub struct MailNotificationChannelConfig {
    pub to: String,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption: Option<String>,
    pub from_address: Option<String>,
    pub from_name: Option<String>,
}

#[derive(SimpleObject)]
pub struct SlackNotificationChannelConfig {
    pub webhook_url: String,
}

#[derive(SimpleObject)]
pub struct MicrosoftTeamsNotificationChannelConfig {
    pub webhook_url: String,
}

#[derive(SimpleObject)]
pub struct DiscordNotificationChannelConfig {
    pub webhook_url: String,
}

#[derive(SimpleObject)]
pub struct WebhookNotificationChannelConfig {
    pub url: String,
}

#[derive(SimpleObject)]
pub struct PagerdutyNotificationChannelConfig {
    pub routing_key: String,
}

#[derive(SimpleObject)]
pub struct BrowserNotificationChannelConfig {
    pub device_count: i32,
}

pub struct NotificationChannel(pub models::NotificationChannel);

impl NotificationChannel {
    /// The channel's settings by camelCase key for its own type, or `None` when it's another type
    /// or a required setting is missing.
    fn typed_config(
        &self,
        channel_type: enums::NotificationChannelType,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        if self.0.channel_type != channel_type {
            return None;
        }

        let settings = self.0.settings();
        let mut typed = serde_json::Map::new();

        for field in channel_fields(channel_type) {
            let value = settings.get(field.key);

            let value = if field.kind == FieldKind::Integer {
                match value {
                    Some(serde_json::Value::Number(number)) => number.as_i64(),
                    Some(serde_json::Value::String(text)) if !text.is_empty() => Some(php_int(text)),
                    _ => None,
                }
                .map(serde_json::Value::from)
            } else {
                value
                    .and_then(serde_json::Value::as_str)
                    .filter(|text| !text.is_empty())
                    .map(serde_json::Value::from)
            };

            match value {
                Some(value) => typed.insert(field.camel.into(), value),
                None if field.required => return None,
                None => typed.insert(field.camel.into(), serde_json::Value::Null),
            };
        }

        Some(typed)
    }

    fn string(typed: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
        typed.get(key).and_then(serde_json::Value::as_str).map(String::from)
    }
}

/// PHP's `(int)` on a numeric string: the leading integer, or zero.
fn php_int(text: &str) -> i64 {
    let text = text.trim();
    let end = text
        .char_indices()
        .take_while(|(index, char)| char.is_ascii_digit() || (*index == 0 && (*char == '-' || *char == '+')))
        .count();

    text[..end].parse().unwrap_or(0)
}

#[Object(rename_fields = "snake_case")]
impl NotificationChannel {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    #[graphql(name = "type")]
    async fn channel_type(&self) -> NotificationChannelType {
        self.0.channel_type.into()
    }

    async fn minimum_open_seconds(&self) -> i32 {
        self.0.minimum_open_seconds
    }

    async fn mail(&self) -> Option<MailNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::Mail)?;

        Some(MailNotificationChannelConfig {
            to: Self::string(&typed, "to")?,
            host: Self::string(&typed, "host"),
            port: typed
                .get("port")
                .and_then(serde_json::Value::as_i64)
                .and_then(|port| i32::try_from(port).ok()),
            username: Self::string(&typed, "username"),
            password: Self::string(&typed, "password"),
            encryption: Self::string(&typed, "encryption"),
            from_address: Self::string(&typed, "fromAddress"),
            from_name: Self::string(&typed, "fromName"),
        })
    }

    async fn slack(&self) -> Option<SlackNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::Slack)?;

        Some(SlackNotificationChannelConfig {
            webhook_url: Self::string(&typed, "webhookUrl")?,
        })
    }

    #[graphql(name = "microsoftTeams")]
    async fn microsoft_teams(&self) -> Option<MicrosoftTeamsNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::MicrosoftTeams)?;

        Some(MicrosoftTeamsNotificationChannelConfig {
            webhook_url: Self::string(&typed, "webhookUrl")?,
        })
    }

    async fn discord(&self) -> Option<DiscordNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::Discord)?;

        Some(DiscordNotificationChannelConfig {
            webhook_url: Self::string(&typed, "webhookUrl")?,
        })
    }

    async fn webhook(&self) -> Option<WebhookNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::Webhook)?;

        Some(WebhookNotificationChannelConfig {
            url: Self::string(&typed, "url")?,
        })
    }

    async fn pagerduty(&self) -> Option<PagerdutyNotificationChannelConfig> {
        let typed = self.typed_config(enums::NotificationChannelType::Pagerduty)?;

        Some(PagerdutyNotificationChannelConfig {
            routing_key: Self::string(&typed, "routingKey")?,
        })
    }

    async fn browser(&self, ctx: &Context<'_>) -> Result<Option<BrowserNotificationChannelConfig>> {
        if self.0.channel_type != enums::NotificationChannelType::Browser {
            return Ok(None);
        }

        let count = loaders::device_count(ctx, self.0.id).await?;

        Ok(Some(BrowserNotificationChannelConfig {
            device_count: i32::try_from(count).unwrap_or(i32::MAX),
        }))
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }
}

pub struct MaintenanceWindow(pub models::MaintenanceWindow);

#[Object(rename_fields = "snake_case")]
impl MaintenanceWindow {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn title(&self) -> &str {
        &self.0.title
    }

    async fn message(&self) -> Option<&str> {
        self.0.message.as_deref()
    }

    async fn starts_at(&self) -> DateTime {
        self.0.starts_at.into()
    }

    async fn ends_at(&self) -> Option<DateTime> {
        date(self.0.ends_at)
    }

    async fn applies_to_all(&self) -> bool {
        self.0.applies_to_all
    }

    async fn cancelled_at(&self) -> Option<DateTime> {
        date(self.0.cancelled_at)
    }

    async fn phase(&self) -> &'static str {
        self.0.phase()
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }

    async fn monitors(&self, ctx: &Context<'_>) -> Result<Vec<Monitor>> {
        Ok(loaders::window_monitors(ctx, self.0.id)
            .await?
            .into_iter()
            .map(Monitor)
            .collect())
    }
}

pub struct ScheduledReport(pub models::ScheduledReport);

#[Object(rename_fields = "snake_case")]
impl ScheduledReport {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    async fn enabled(&self) -> bool {
        self.0.enabled
    }

    #[graphql(name = "type")]
    async fn report_type(&self) -> ScheduledReportType {
        self.0.report_type.into()
    }

    async fn cadence(&self) -> ScheduledReportCadence {
        self.0.cadence.into()
    }

    async fn send_time(&self) -> &str {
        &self.0.send_time
    }

    async fn weekday(&self) -> Option<i32> {
        self.0.weekday
    }

    async fn day_of_month(&self) -> Option<i32> {
        self.0.day_of_month
    }

    async fn scope(&self) -> ScheduledReportScope {
        self.0.scope.into()
    }

    async fn tags(&self) -> Vec<String> {
        self.0.tag_list().to_vec()
    }

    async fn recipients(&self) -> Vec<String> {
        self.0.recipients.to_vec()
    }

    async fn next_run_at(&self) -> Option<DateTime> {
        date(self.0.next_run_at)
    }

    async fn last_sent_at(&self) -> Option<DateTime> {
        date(self.0.last_sent_at)
    }

    async fn last_error(&self) -> Option<&str> {
        self.0.last_error.as_deref()
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }

    async fn monitors(&self, ctx: &Context<'_>) -> Result<Vec<Monitor>> {
        Ok(loaders::report_monitors(ctx, self.0.id)
            .await?
            .into_iter()
            .map(Monitor)
            .collect())
    }
}

pub struct StatusPageListing(pub models::StatusPageMonitor);

#[Object(rename_fields = "snake_case")]
impl StatusPageListing {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn public_name(&self) -> Option<&str> {
        self.0.public_name.as_deref()
    }

    async fn sort(&self) -> i32 {
        self.0.sort
    }

    async fn monitor(&self, ctx: &Context<'_>) -> Result<Option<Monitor>> {
        Ok(loaders::monitor(ctx, self.0.monitor_id).await?.map(Monitor))
    }
}

pub struct IncidentUpdate(pub models::IncidentUpdate);

#[Object(rename_fields = "snake_case")]
impl IncidentUpdate {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn status(&self) -> IncidentStatus {
        self.0.status.into()
    }

    async fn message(&self) -> &str {
        &self.0.message
    }

    async fn posted_at(&self) -> Option<DateTime> {
        Some(self.0.posted_at.into())
    }
}

pub struct Incident(pub models::Incident);

#[Object(rename_fields = "snake_case")]
impl Incident {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn title(&self) -> &str {
        &self.0.title
    }

    async fn status(&self) -> IncidentStatus {
        self.0.status.into()
    }

    async fn impact(&self) -> IncidentImpact {
        self.0.impact.into()
    }

    async fn started_at(&self) -> Option<DateTime> {
        Some(self.0.started_at.into())
    }

    async fn resolved_at(&self) -> Option<DateTime> {
        date(self.0.resolved_at)
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }

    #[graphql(name = "statusPage")]
    async fn status_page(&self, ctx: &Context<'_>) -> Result<Option<StatusPage>> {
        Ok(loaders::status_page(ctx, self.0.status_page_id).await?.map(StatusPage))
    }

    async fn updates(&self, ctx: &Context<'_>) -> Result<Vec<IncidentUpdate>> {
        Ok(loaders::updates(ctx, self.0.id)
            .await?
            .into_iter()
            .map(IncidentUpdate)
            .collect())
    }

    async fn monitors(&self, ctx: &Context<'_>) -> Result<Vec<Monitor>> {
        Ok(loaders::incident_monitors(ctx, self.0.id)
            .await?
            .into_iter()
            .map(Monitor)
            .collect())
    }
}

pub struct StatusPage(pub models::StatusPage);

#[Object(rename_fields = "snake_case")]
impl StatusPage {
    async fn id(&self) -> ID {
        id(self.0.id)
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    async fn slug(&self) -> &str {
        &self.0.slug
    }

    async fn custom_domain(&self) -> Option<&str> {
        self.0.custom_domain.as_deref()
    }

    async fn headline(&self) -> Option<&str> {
        self.0.headline.as_deref()
    }

    async fn description(&self) -> Option<&str> {
        self.0.description.as_deref()
    }

    async fn logo_url(&self) -> Option<&str> {
        self.0.logo_url.as_deref()
    }

    async fn favicon_url(&self) -> Option<&str> {
        self.0.favicon_url.as_deref()
    }

    async fn footer_text(&self) -> Option<&str> {
        self.0.footer_text.as_deref()
    }

    async fn custom_css(&self) -> Option<&str> {
        self.0.custom_css.as_deref()
    }

    async fn theme(&self) -> StatusPageTheme {
        self.0.theme.into()
    }

    async fn published(&self) -> bool {
        self.0.published
    }

    async fn show_targets(&self) -> bool {
        self.0.show_targets
    }

    async fn show_check_details(&self) -> bool {
        self.0.show_check_details
    }

    async fn show_tags(&self) -> bool {
        self.0.show_tags
    }

    async fn show_maintenance_details(&self) -> bool {
        self.0.show_maintenance_details
    }

    #[graphql(name = "passwordProtected")]
    async fn password_protected(&self) -> bool {
        self.0.is_password_protected()
    }

    async fn refresh_seconds(&self) -> i32 {
        self.0.refresh_seconds
    }

    #[graphql(name = "pathUrl")]
    async fn path_url(&self) -> String {
        self.0.path_url()
    }

    #[graphql(name = "publicUrl")]
    async fn public_url(&self) -> String {
        self.0.public_url()
    }

    async fn health(&self, ctx: &Context<'_>) -> Result<StatusPageHealth> {
        let health = loaders::health(ctx, self.0.id).await?;

        Ok(health
            .unwrap_or_else(|| enums::StatusPageHealth::from_statuses(&[], &[]))
            .into())
    }

    async fn created_at(&self) -> Option<DateTime> {
        Some(self.0.created_at.into())
    }

    async fn updated_at(&self) -> Option<DateTime> {
        Some(self.0.updated_at.into())
    }

    async fn listings(&self, ctx: &Context<'_>) -> Result<Vec<StatusPageListing>> {
        Ok(loaders::listings(ctx, self.0.id)
            .await?
            .into_iter()
            .map(StatusPageListing)
            .collect())
    }

    async fn monitors(&self, ctx: &Context<'_>) -> Result<Vec<Monitor>> {
        Ok(loaders::page_monitors(ctx, self.0.id)
            .await?
            .into_iter()
            .map(Monitor)
            .collect())
    }

    async fn incidents(&self, ctx: &Context<'_>) -> Result<Vec<Incident>> {
        Ok(loaders::incidents(ctx, self.0.id)
            .await?
            .into_iter()
            .map(Incident)
            .collect())
    }
}

/// Parses a GraphQL `ID` as a UUID, or `None` when it isn't one.
pub fn uuid(id: &ID) -> Option<Uuid> {
    id.as_str().parse().ok()
}

pub fn uuids(ids: &[ID]) -> Vec<Uuid> {
    ids.iter().filter_map(uuid).collect()
}
