use async_graphql::{ID, Object, Result};

use super::Resolve;
use super::types::{
    Incident, MaintenanceWindow, Monitor, NotificationChannel, Probe, ScheduledReport, StatusPage, uuid,
};
use crate::models;

pub struct Query;

#[Object]
impl Query {
    async fn monitor(&self, id: ID) -> Result<Option<Monitor>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(
            models::Monitor::first_where(models::Monitor::id.eq(id) & models::Monitor::not_deleted())
                .await
                .resolve()?
                .map(Monitor),
        )
    }

    async fn monitors(&self, tag: Option<String>) -> Result<Vec<Monitor>> {
        let mut condition = models::Monitor::not_deleted();

        if let Some(tag) = tag.as_deref() {
            condition = condition & models::Monitor::tagged(tag);
        }

        let monitors = models::Monitor::query().filter(condition).get().await.resolve()?;

        Ok(monitors.into_iter().map(Monitor).collect())
    }

    #[graphql(name = "notificationChannel")]
    async fn notification_channel(&self, id: ID) -> Result<Option<NotificationChannel>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(models::NotificationChannel::find(id)
            .await
            .resolve()?
            .map(NotificationChannel))
    }

    #[graphql(name = "notificationChannels")]
    async fn notification_channels(&self) -> Result<Vec<NotificationChannel>> {
        let channels = models::NotificationChannel::query().get().await.resolve()?;

        Ok(channels.into_iter().map(NotificationChannel).collect())
    }

    async fn probes(&self) -> Result<Vec<Probe>> {
        let probes = models::Probe::query().get().await.resolve()?;

        Ok(probes.into_iter().map(Probe).collect())
    }

    #[graphql(name = "maintenanceWindow")]
    async fn maintenance_window(&self, id: ID) -> Result<Option<MaintenanceWindow>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(models::MaintenanceWindow::find(id)
            .await
            .resolve()?
            .map(MaintenanceWindow))
    }

    #[graphql(name = "maintenanceWindows")]
    async fn maintenance_windows(&self) -> Result<Vec<MaintenanceWindow>> {
        let windows = models::MaintenanceWindow::query().get().await.resolve()?;

        Ok(windows.into_iter().map(MaintenanceWindow).collect())
    }

    #[graphql(name = "scheduledReport")]
    async fn scheduled_report(&self, id: ID) -> Result<Option<ScheduledReport>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(models::ScheduledReport::find(id).await.resolve()?.map(ScheduledReport))
    }

    #[graphql(name = "scheduledReports")]
    async fn scheduled_reports(&self) -> Result<Vec<ScheduledReport>> {
        let reports = models::ScheduledReport::query().get().await.resolve()?;

        Ok(reports.into_iter().map(ScheduledReport).collect())
    }

    #[graphql(name = "statusPage")]
    async fn status_page(&self, id: ID) -> Result<Option<StatusPage>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(models::StatusPage::find(id).await.resolve()?.map(StatusPage))
    }

    #[graphql(name = "statusPages")]
    async fn status_pages(&self) -> Result<Vec<StatusPage>> {
        let pages = models::StatusPage::query().get().await.resolve()?;

        Ok(pages.into_iter().map(StatusPage).collect())
    }

    async fn incident(&self, id: ID) -> Result<Option<Incident>> {
        let Some(id) = uuid(&id) else {
            return Ok(None);
        };

        Ok(models::Incident::find(id).await.resolve()?.map(Incident))
    }
}
