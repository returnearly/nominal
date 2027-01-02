mod check;
mod interface_auth;
mod monitor;
mod notification;
mod scheduled_report;
mod status_page;

pub use check::{AggregateGranularity, ConditionComparator, ConditionPlaceholder, UptimeWindow};
pub use interface_auth::InterfaceAuth;
pub use monitor::{
    BodyEncoding, DnsQueryType, HeartbeatSignal, HttpMethod, IpFamily, MonitorStatus, MonitorType, StartTls,
};
pub use notification::{AlertKind, NotificationChannelType};
pub use scheduled_report::{ScheduledReportCadence, ScheduledReportScope, ScheduledReportType};
pub use status_page::{IncidentImpact, IncidentStatus, StatusPageHealth, StatusPageTheme};

#[cfg(test)]
mod tests {
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::*;

    fn assert_round_trips<T>(variants: &[T], as_str: impl Fn(&T) -> &'static str)
    where
        T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        for variant in variants {
            let value = as_str(variant);

            assert_eq!(serde_json::to_value(variant).unwrap(), value);
            assert_eq!(&serde_json::from_value::<T>(value.into()).unwrap(), variant);
        }
    }

    #[test]
    fn stored_values_match_the_php_backed_enums() {
        assert_round_trips(&MonitorType::ALL, |v| v.as_str());
        assert_round_trips(&MonitorStatus::ALL, |v| v.as_str());
        assert_round_trips(&DnsQueryType::ALL, |v| v.as_str());
        assert_round_trips(&HttpMethod::ALL, |v| v.as_str());
        assert_round_trips(&StartTls::ALL, |v| v.as_str());
        assert_round_trips(&BodyEncoding::ALL, |v| v.as_str());
        assert_round_trips(&IpFamily::ALL, |v| v.as_str());
        assert_round_trips(&HeartbeatSignal::ALL, |v| v.as_str());
        assert_round_trips(&AggregateGranularity::ALL, |v| v.as_str());
        assert_round_trips(&ConditionComparator::ALL, |v| v.as_str());
        assert_round_trips(&ConditionPlaceholder::ALL, |v| v.as_str());
        assert_round_trips(&UptimeWindow::ALL, |v| v.as_str());
        assert_round_trips(&NotificationChannelType::ALL, |v| v.as_str());
        assert_round_trips(&AlertKind::ALL, |v| v.as_str());
        assert_round_trips(&IncidentStatus::ALL, |v| v.as_str());
        assert_round_trips(&IncidentImpact::ALL, |v| v.as_str());
        assert_round_trips(&StatusPageTheme::ALL, |v| v.as_str());
        assert_round_trips(&StatusPageHealth::ALL, |v| v.as_str());
        assert_round_trips(&ScheduledReportCadence::ALL, |v| v.as_str());
        assert_round_trips(&ScheduledReportScope::ALL, |v| v.as_str());
        assert_round_trips(&ScheduledReportType::ALL, |v| v.as_str());
        assert_round_trips(&InterfaceAuth::ALL, |v| v.as_str());
    }

    #[test]
    fn spot_check_php_values() {
        assert_eq!(MonitorType::GraphQl.as_str(), "graphql");
        assert_eq!(MonitorType::WebSocket.as_str(), "websocket");
        assert_eq!(NotificationChannelType::Browser.as_str(), "web_push");
        assert_eq!(NotificationChannelType::MicrosoftTeams.as_str(), "microsoft_teams");
        assert_eq!(DnsQueryType::Aaaa.as_str(), "AAAA");
        assert_eq!(HttpMethod::Delete.as_str(), "DELETE");
        assert_eq!(StatusPageHealth::PartialOutage.as_str(), "partial_outage");
    }
}
