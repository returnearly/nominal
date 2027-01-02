use async_graphql::{ID, Object, Result};
use laravel::str::Uuid;

use super::Resolve;
use super::inputs::{
    AddIncidentUpdateInput, CreateIncidentInput, CreateMaintenanceWindowInput, CreateMonitorInput,
    CreateNotificationChannelInput, CreateScheduledReportInput, CreateStatusPageInput, UpdateAlertPolicyInput,
    UpdateIncidentInput, UpdateMaintenanceWindowInput, UpdateMonitorInput, UpdateNotificationChannelInput,
    UpdateScheduledReportInput, UpdateStatusPageInput,
};
use super::scalars::DateTime;
use super::types::{
    AlertPolicy, Incident, MaintenanceWindow, Monitor, NotificationChannel, ScheduledReport, StatusPage, uuid,
};
use crate::actions::{self, MaintenanceWindowInput, model_not_found};
use crate::models;

pub struct Mutation;

fn key(id: &ID, model: &str) -> laravel::Result<Uuid> {
    uuid(id).ok_or_else(|| model_not_found(model, id.as_str()))
}

async fn monitor(id: &ID) -> laravel::Result<models::Monitor> {
    let uuid = key(id, "Monitor")?;

    models::Monitor::first_where(models::Monitor::id.eq(uuid) & models::Monitor::not_deleted())
        .await?
        .ok_or_else(|| model_not_found("Monitor", uuid))
}

async fn notification_channel(id: &ID) -> laravel::Result<models::NotificationChannel> {
    let uuid = key(id, "NotificationChannel")?;

    models::NotificationChannel::find(uuid)
        .await?
        .ok_or_else(|| model_not_found("NotificationChannel", uuid))
}

async fn maintenance_window(id: &ID) -> laravel::Result<models::MaintenanceWindow> {
    let uuid = key(id, "MaintenanceWindow")?;

    models::MaintenanceWindow::find(uuid)
        .await?
        .ok_or_else(|| model_not_found("MaintenanceWindow", uuid))
}

async fn scheduled_report(id: &ID) -> laravel::Result<models::ScheduledReport> {
    let uuid = key(id, "ScheduledReport")?;

    models::ScheduledReport::find(uuid)
        .await?
        .ok_or_else(|| model_not_found("ScheduledReport", uuid))
}

async fn status_page(id: &ID) -> laravel::Result<models::StatusPage> {
    let uuid = key(id, "StatusPage")?;

    models::StatusPage::find(uuid)
        .await?
        .ok_or_else(|| model_not_found("StatusPage", uuid))
}

async fn incident(id: &ID) -> laravel::Result<models::Incident> {
    let uuid = key(id, "Incident")?;

    models::Incident::find(uuid)
        .await?
        .ok_or_else(|| model_not_found("Incident", uuid))
}

#[Object]
impl Mutation {
    async fn create_monitor(&self, input: CreateMonitorInput) -> Result<Monitor> {
        Ok(Monitor(actions::save_monitor(input.into(), None).await.resolve()?))
    }

    async fn update_monitor(&self, id: ID, input: UpdateMonitorInput) -> Result<Monitor> {
        let monitor = monitor(&id).await.resolve()?;

        Ok(Monitor(
            actions::save_monitor(input.into(), Some(monitor)).await.resolve()?,
        ))
    }

    async fn delete_monitor(&self, id: ID) -> Result<bool> {
        let mut monitor = monitor(&id).await.resolve()?;
        monitor.soft_delete().await.resolve()?;

        Ok(true)
    }

    async fn create_notification_channel(&self, input: CreateNotificationChannelInput) -> Result<NotificationChannel> {
        let channel = actions::save_notification_channel(input.into(), None).await.resolve()?;

        Ok(NotificationChannel(channel))
    }

    async fn update_notification_channel(
        &self,
        id: ID,
        input: UpdateNotificationChannelInput,
    ) -> Result<NotificationChannel> {
        let channel = notification_channel(&id).await.resolve()?;
        let channel = actions::save_notification_channel(input.into(), Some(channel))
            .await
            .resolve()?;

        Ok(NotificationChannel(channel))
    }

    async fn delete_notification_channel(&self, id: ID) -> Result<bool> {
        let channel = notification_channel(&id).await.resolve()?;
        channel.delete().await.resolve()?;

        Ok(true)
    }

    async fn sync_monitor_channels(&self, monitor_id: ID, channel_ids: Vec<ID>) -> Result<Monitor> {
        let monitor = monitor(&monitor_id).await.resolve()?;
        let mut ids = Vec::with_capacity(channel_ids.len());

        for id in &channel_ids {
            ids.push(key(id, "NotificationChannel").resolve()?);
        }

        actions::sync_monitor_channels(&monitor, &ids).await.resolve()?;

        Ok(Monitor(monitor))
    }

    async fn update_alert_policy(
        &self,
        monitor_id: ID,
        channel_id: ID,
        input: UpdateAlertPolicyInput,
    ) -> Result<AlertPolicy> {
        let monitor = monitor(&monitor_id).await.resolve()?;
        let channel_id = key(&channel_id, "NotificationChannel").resolve()?;
        let (channel, policy) = actions::update_alert_policy(&monitor, channel_id, input.into())
            .await
            .resolve()?;

        Ok(AlertPolicy(channel, policy))
    }

    async fn create_maintenance_window(&self, input: CreateMaintenanceWindowInput) -> Result<MaintenanceWindow> {
        let window = actions::save_maintenance_window(input.into(), None).await.resolve()?;

        Ok(MaintenanceWindow(window))
    }

    async fn update_maintenance_window(
        &self,
        id: ID,
        input: UpdateMaintenanceWindowInput,
    ) -> Result<MaintenanceWindow> {
        let window = maintenance_window(&id).await.resolve()?;
        let window = actions::save_maintenance_window(input.into(), Some(window))
            .await
            .resolve()?;

        Ok(MaintenanceWindow(window))
    }

    async fn end_maintenance_window(&self, id: ID) -> Result<MaintenanceWindow> {
        let window = maintenance_window(&id).await.resolve()?;

        Ok(MaintenanceWindow(
            actions::end_maintenance_window(window).await.resolve()?,
        ))
    }

    async fn delete_maintenance_window(&self, id: ID) -> Result<bool> {
        let window = maintenance_window(&id).await.resolve()?;
        window.delete().await.resolve()?;

        Ok(true)
    }

    async fn start_monitor_maintenance(
        &self,
        monitor_id: ID,
        title: Option<String>,
        message: Option<String>,
        ends_at: Option<DateTime>,
    ) -> Result<MaintenanceWindow> {
        let monitor = monitor(&monitor_id).await.resolve()?;
        let input = MaintenanceWindowInput {
            title: Some(title.unwrap_or_else(|| "Maintenance".into())),
            message: Some(message),
            ends_at: Some(ends_at.map(|at| at.0)),
            ..MaintenanceWindowInput::default()
        };

        let window = actions::start_monitor_maintenance(&monitor, input).await.resolve()?;

        Ok(MaintenanceWindow(window))
    }

    async fn end_monitor_maintenance(&self, monitor_id: ID) -> Result<Monitor> {
        let found = monitor(&monitor_id).await.resolve()?;
        actions::end_monitor_maintenance(&found).await.resolve()?;

        Ok(Monitor(monitor(&monitor_id).await.resolve()?))
    }

    async fn pause_monitor(&self, monitor_id: ID) -> Result<Monitor> {
        let mut monitor = monitor(&monitor_id).await.resolve()?;
        actions::pause_monitor(&mut monitor).await.resolve()?;

        Ok(Monitor(monitor))
    }

    async fn resume_monitor(&self, monitor_id: ID) -> Result<Monitor> {
        let mut monitor = monitor(&monitor_id).await.resolve()?;
        actions::resume_monitor(&mut monitor).await.resolve()?;

        Ok(Monitor(monitor))
    }

    async fn clear_monitor_statistics(&self, monitor_id: ID) -> Result<Monitor> {
        let mut monitor = monitor(&monitor_id).await.resolve()?;
        actions::clear_monitor_statistics(&mut monitor).await.resolve()?;

        Ok(Monitor(monitor))
    }

    async fn create_scheduled_report(&self, input: CreateScheduledReportInput) -> Result<ScheduledReport> {
        let report = actions::save_scheduled_report(input.into(), None).await.resolve()?;

        Ok(ScheduledReport(report))
    }

    async fn update_scheduled_report(&self, id: ID, input: UpdateScheduledReportInput) -> Result<ScheduledReport> {
        let report = scheduled_report(&id).await.resolve()?;
        let report = actions::save_scheduled_report(input.into(), Some(report))
            .await
            .resolve()?;

        Ok(ScheduledReport(report))
    }

    async fn delete_scheduled_report(&self, id: ID) -> Result<bool> {
        let report = scheduled_report(&id).await.resolve()?;
        report.delete().await.resolve()?;

        Ok(true)
    }

    async fn send_scheduled_report(&self, id: ID) -> Result<ScheduledReport> {
        let mut report = scheduled_report(&id).await.resolve()?;
        actions::send_scheduled_report(&mut report, false).await.resolve()?;

        Ok(ScheduledReport(report))
    }

    async fn create_status_page(&self, input: CreateStatusPageInput) -> Result<StatusPage> {
        Ok(StatusPage(
            actions::save_status_page(input.into(), None).await.resolve()?,
        ))
    }

    async fn update_status_page(&self, id: ID, input: UpdateStatusPageInput) -> Result<StatusPage> {
        let page = status_page(&id).await.resolve()?;

        Ok(StatusPage(
            actions::save_status_page(input.into(), Some(page)).await.resolve()?,
        ))
    }

    async fn delete_status_page(&self, id: ID) -> Result<bool> {
        let page = status_page(&id).await.resolve()?;
        page.delete().await.resolve()?;

        Ok(true)
    }

    async fn create_incident(&self, input: CreateIncidentInput) -> Result<Incident> {
        if uuid(&input.status_page_id).is_none() {
            return Err(model_not_found("StatusPage", input.status_page_id.as_str())).resolve();
        }

        Ok(Incident(actions::save_incident(input.into(), None).await.resolve()?))
    }

    async fn update_incident(&self, id: ID, input: UpdateIncidentInput) -> Result<Incident> {
        let incident = incident(&id).await.resolve()?;

        Ok(Incident(
            actions::save_incident(input.into(), Some(incident)).await.resolve()?,
        ))
    }

    async fn delete_incident(&self, id: ID) -> Result<bool> {
        let incident = incident(&id).await.resolve()?;
        incident.delete().await.resolve()?;

        Ok(true)
    }

    async fn add_incident_update(&self, incident_id: ID, input: AddIncidentUpdateInput) -> Result<Incident> {
        let mut incident = incident(&incident_id).await.resolve()?;
        actions::add_incident_update(&mut incident, input.into())
            .await
            .resolve()?;

        Ok(Incident(incident))
    }
}
