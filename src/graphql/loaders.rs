//! Batches the lookups of sibling resolvers, so a list of monitors loads its relations with one
//! query per relation.

use std::collections::{HashMap, HashSet};

use async_graphql::{Context, Result};
use futures::channel::oneshot;
use laravel::str::Uuid;
use parking_lot::Mutex;

use super::graphql_error;
use crate::actions::{MonitorUptime, compute_monitor_uptime};
use crate::enums::StatusPageHealth;
use crate::models::*;

type Loaded<V> = std::result::Result<Option<V>, async_graphql::Error>;

/// Collects the keys sibling resolvers ask for and loads them together. The first caller runs
/// the query in its own task, which keeps the application's database context.
pub struct Batch<V> {
    pending: Mutex<Vec<(Uuid, oneshot::Sender<Loaded<V>>)>>,
}

impl<V> Default for Batch<V> {
    fn default() -> Self {
        Self {
            pending: Mutex::default(),
        }
    }
}

impl<V: Clone> Batch<V> {
    pub async fn load(
        &self,
        key: Uuid,
        fetch: impl AsyncFnOnce(Vec<Uuid>) -> laravel::Result<HashMap<Uuid, V>>,
    ) -> Result<Option<V>> {
        let (sender, receiver) = oneshot::channel();
        let leads = {
            let mut pending = self.pending.lock();
            pending.push((key, sender));
            pending.len() == 1
        };

        if leads {
            tokio::task::yield_now().await;

            let waiting = std::mem::take(&mut *self.pending.lock());
            let keys: HashSet<Uuid> = waiting.iter().map(|(key, _)| *key).collect();
            let loaded = fetch(keys.into_iter().collect()).await.map_err(graphql_error);

            for (key, sender) in waiting {
                let _ = sender.send(match &loaded {
                    Ok(values) => Ok(values.get(&key).cloned()),
                    Err(error) => Err(error.clone()),
                });
            }
        }

        receiver
            .await
            .map_err(|_| async_graphql::Error::new("Internal server error"))?
    }

    pub async fn load_or_default(
        &self,
        key: Uuid,
        fetch: impl AsyncFnOnce(Vec<Uuid>) -> laravel::Result<HashMap<Uuid, V>>,
    ) -> Result<V>
    where
        V: Default,
    {
        Ok(self.load(key, fetch).await?.unwrap_or_default())
    }
}

fn group<T>(rows: Vec<T>, key: impl Fn(&T) -> Uuid) -> HashMap<Uuid, Vec<T>> {
    let mut groups: HashMap<Uuid, Vec<T>> = HashMap::new();
    for row in rows {
        groups.entry(key(&row)).or_default().push(row);
    }
    groups
}

fn some<T>(rows: impl IntoIterator<Item = (Uuid, T)>) -> HashMap<Uuid, Option<T>> {
    rows.into_iter().map(|(id, row)| (id, Some(row))).collect()
}

macro_rules! loaders {
    ($($name:ident: $value:ty => |$ids:ident| $fetch:expr;)*) => {
        /// One request's batch loaders.
        #[derive(Default)]
        pub struct Loaders {
            $($name: Batch<$value>,)*
        }

        $(pub async fn $name(ctx: &Context<'_>, id: Uuid) -> Result<$value> {
            ctx.data::<Loaders>()?
                .$name
                .load_or_default(id, async |$ids: Vec<Uuid>| -> laravel::Result<HashMap<Uuid, $value>> { $fetch })
                .await
        })*
    };
}

macro_rules! many {
    ($parent:ident, $relation:ident, $ids:ident) => {
        Ok($parent::query()
            .filter($parent::id.is_in($ids))
            .with($parent::$relation)
            .get()
            .await?
            .into_iter()
            .map(|parent| (parent.id, parent.$relation.to_vec()))
            .collect())
    };
}

loaders! {
    probe: Option<Probe> => |ids| Ok(some(Probe::query().filter(Probe::id.is_in(ids)).get().await?.into_iter().map(|row| (row.id, row))));
    monitor: Option<Monitor> => |ids| Ok(Monitor::query()
        .filter(Monitor::id.is_in(ids) & Monitor::not_deleted())
        .get().await?.into_iter().map(|row| (row.id, Some(row))).collect());
    status_page: Option<StatusPage> => |ids| Ok(StatusPage::query()
        .filter(StatusPage::id.is_in(ids))
        .get().await?.into_iter().map(|row| (row.id, Some(row))).collect());

    uptime: MonitorUptime => |ids| compute_monitor_uptime(&ids).await;
    active_window: Option<MaintenanceWindow> => |ids| Ok(some(MaintenanceWindow::active_for(ids).await?));
    conditions: Vec<MonitorCondition> => |ids| Ok(group(MonitorCondition::query()
        .filter(MonitorCondition::monitor_id.is_in(ids))
        .order_by(MonitorCondition::sort.asc())
        .get().await?, |row| row.monitor_id));
    probes: Vec<Probe> => |ids| many!(Monitor, probes, ids);
    channels: Vec<NotificationChannel> => |ids| Ok(Monitor::query()
        .filter(Monitor::id.is_in(ids))
        .with(Monitor::notification_channels)
        .get().await?
        .into_iter()
        .map(|monitor| (monitor.id, monitor.notification_channels.iter().map(|joined| joined.model.clone()).collect()))
        .collect());
    alert_policies: Vec<(NotificationChannel, MonitorNotificationChannel)> => |ids| Ok(Monitor::query()
        .filter(Monitor::id.is_in(ids))
        .with(Monitor::notification_channels)
        .get().await?
        .into_iter()
        .map(|monitor| (monitor.id, monitor.notification_channels.iter().map(|joined| (joined.model.clone(), joined.join.clone())).collect()))
        .collect());
    checks: Vec<CheckResult> => |ids| Ok(group(CheckResult::query()
        .filter(CheckResult::monitor_id.is_in(ids))
        .order_by(CheckResult::checked_at.asc())
        .get().await?, |row| row.monitor_id));
    aggregates: Vec<CheckAggregate> => |ids| Ok(group(CheckAggregate::query()
        .filter(CheckAggregate::monitor_id.is_in(ids))
        .order_by(CheckAggregate::period_start.asc())
        .get().await?, |row| row.monitor_id));

    device_count: u64 => |ids| Ok(NotificationChannel::query()
        .filter(NotificationChannel::id.is_in(ids))
        .with_count(NotificationChannel::push_subscriptions)
        .get().await?
        .into_iter().map(|channel| (channel.id, channel.push_subscriptions.count())).collect());

    window_monitors: Vec<Monitor> => |ids| many!(MaintenanceWindow, monitors, ids);
    report_monitors: Vec<Monitor> => |ids| many!(ScheduledReport, monitors, ids);
    incident_monitors: Vec<Monitor> => |ids| many!(Incident, monitors, ids);
    page_monitors: Vec<Monitor> => |ids| many!(StatusPage, monitors, ids);

    updates: Vec<IncidentUpdate> => |ids| Ok(group(IncidentUpdate::query()
        .filter(IncidentUpdate::incident_id.is_in(ids))
        .order_by(IncidentUpdate::posted_at.asc())
        .get().await?, |row| row.incident_id));
    listings: Vec<StatusPageMonitor> => |ids| Ok(group(StatusPageMonitor::query()
        .filter(StatusPageMonitor::status_page_id.is_in(ids))
        .order_by(StatusPageMonitor::sort.asc())
        .get().await?, |row| row.status_page_id));
    incidents: Vec<Incident> => |ids| Ok(group(Incident::query()
        .filter(Incident::status_page_id.is_in(ids))
        .get().await?, |row| row.status_page_id));

    health: Option<StatusPageHealth> => |ids| Ok(some(StatusPage::health_of(ids).await?));
}
