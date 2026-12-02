use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::MonitorType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AggregateGranularity {
    Hour,
    Day,
}

impl AggregateGranularity {
    pub const ALL: [Self; 2] = [Self::Hour, Self::Day];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum ConditionComparator {
    #[serde(rename = "==")]
    Equal,
    #[serde(rename = "!=")]
    NotEqual,
    #[serde(rename = "<")]
    LessThan,
    #[serde(rename = "<=")]
    LessThanOrEqual,
    #[serde(rename = ">")]
    GreaterThan,
    #[serde(rename = ">=")]
    GreaterThanOrEqual,
}

impl ConditionComparator {
    pub const ALL: [Self; 6] = [
        Self::Equal,
        Self::NotEqual,
        Self::LessThan,
        Self::LessThanOrEqual,
        Self::GreaterThan,
        Self::GreaterThanOrEqual,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::LessThan => "<",
            Self::LessThanOrEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanOrEqual => ">=",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum ConditionPlaceholder {
    #[serde(rename = "[STATUS]")]
    Status,
    #[serde(rename = "[BODY]")]
    Body,
    #[serde(rename = "[REDIRECT]")]
    Redirect,
    #[serde(rename = "[CONNECTED]")]
    Connected,
    #[serde(rename = "[RESPONSE_TIME]")]
    ResponseTime,
    #[serde(rename = "[IP]")]
    Ip,
    #[serde(rename = "[CERTIFICATE_EXPIRATION]")]
    CertificateExpiration,
    #[serde(rename = "[DOMAIN_EXPIRATION]")]
    DomainExpiration,
    #[serde(rename = "[DNS_RCODE]")]
    DnsRcode,
}

impl ConditionPlaceholder {
    pub const ALL: [Self; 9] = [
        Self::Status,
        Self::Body,
        Self::Redirect,
        Self::Connected,
        Self::ResponseTime,
        Self::Ip,
        Self::CertificateExpiration,
        Self::DomainExpiration,
        Self::DnsRcode,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Status => "[STATUS]",
            Self::Body => "[BODY]",
            Self::Redirect => "[REDIRECT]",
            Self::Connected => "[CONNECTED]",
            Self::ResponseTime => "[RESPONSE_TIME]",
            Self::Ip => "[IP]",
            Self::CertificateExpiration => "[CERTIFICATE_EXPIRATION]",
            Self::DomainExpiration => "[DOMAIN_EXPIRATION]",
            Self::DnsRcode => "[DNS_RCODE]",
        }
    }

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|placeholder| placeholder.as_str() == value)
    }

    pub fn comparators(self) -> &'static [ConditionComparator] {
        match self {
            Self::Connected | Self::Ip | Self::DnsRcode | Self::Redirect => {
                &[ConditionComparator::Equal, ConditionComparator::NotEqual]
            }
            _ => &ConditionComparator::ALL,
        }
    }

    pub fn default_comparator(self) -> ConditionComparator {
        match self {
            Self::ResponseTime => ConditionComparator::LessThan,
            Self::CertificateExpiration | Self::DomainExpiration => ConditionComparator::GreaterThan,
            _ => self.comparators()[0],
        }
    }

    pub fn default_value(self) -> &'static str {
        match self {
            Self::Status => "200",
            Self::Connected => "true",
            Self::ResponseTime => "50",
            Self::CertificateExpiration => "48h",
            Self::DomainExpiration => "720h",
            Self::DnsRcode => "NOERROR",
            Self::Body | Self::Ip | Self::Redirect => "",
        }
    }

    pub fn for_type(monitor_type: MonitorType) -> &'static [Self] {
        match monitor_type {
            MonitorType::Http | MonitorType::GraphQl => &[
                Self::Status,
                Self::Body,
                Self::Redirect,
                Self::Connected,
                Self::ResponseTime,
                Self::Ip,
                Self::CertificateExpiration,
                Self::DomainExpiration,
            ],
            MonitorType::Ping => &[Self::Connected, Self::ResponseTime, Self::Ip, Self::DomainExpiration],
            MonitorType::Tcp
            | MonitorType::Udp
            | MonitorType::WebSocket
            | MonitorType::Mysql
            | MonitorType::Redis
            | MonitorType::Postgres => &[
                Self::Connected,
                Self::ResponseTime,
                Self::Ip,
                Self::Body,
                Self::DomainExpiration,
            ],
            MonitorType::Dns => &[
                Self::DnsRcode,
                Self::Body,
                Self::Connected,
                Self::ResponseTime,
                Self::Ip,
            ],
            MonitorType::Tls => &[
                Self::Connected,
                Self::CertificateExpiration,
                Self::ResponseTime,
                Self::Ip,
                Self::Body,
                Self::DomainExpiration,
            ],
            MonitorType::Heartbeat => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum UptimeWindow {
    #[serde(rename = "1h")]
    OneHour,
    #[serde(rename = "24h")]
    TwentyFourHours,
    #[serde(rename = "7d")]
    SevenDays,
    #[serde(rename = "30d")]
    ThirtyDays,
    #[serde(rename = "90d")]
    NinetyDays,
}

impl UptimeWindow {
    pub const ALL: [Self; 5] = [
        Self::OneHour,
        Self::TwentyFourHours,
        Self::SevenDays,
        Self::ThirtyDays,
        Self::NinetyDays,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OneHour => "1h",
            Self::TwentyFourHours => "24h",
            Self::SevenDays => "7d",
            Self::ThirtyDays => "30d",
            Self::NinetyDays => "90d",
        }
    }

    pub fn hours(self) -> i64 {
        match self {
            Self::OneHour => 1,
            Self::TwentyFourHours => 24,
            Self::SevenDays => 24 * 7,
            Self::ThirtyDays => 24 * 30,
            Self::NinetyDays => 24 * 90,
        }
    }
}
