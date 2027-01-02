use std::sync::Arc;

use laravel::time::Timestamp;

use crate::checking::{DomainExpirationReader, DomainHostname};
use crate::enums::ConditionPlaceholder;
use crate::models::Monitor;

/// Whether any expression references `[DOMAIN_EXPIRATION]`.
pub fn detect_domain_expiration_condition<S: AsRef<str>>(expressions: &[S]) -> bool {
    let placeholder = ConditionPlaceholder::DomainExpiration.as_str();

    expressions
        .iter()
        .any(|expression| expression.as_ref().contains(placeholder))
}

/// Looks up the registration expiry of a monitor's domain, only when one of its conditions asks for it.
#[derive(Clone)]
pub struct LookupDomainExpiration {
    reader: Arc<dyn DomainExpirationReader>,
}

impl LookupDomainExpiration {
    pub const MINIMUM_INTERVAL_SECONDS: i32 = 300;

    pub fn new(reader: Arc<dyn DomainExpirationReader>) -> Self {
        Self { reader }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> Option<Timestamp> {
        if !monitor.monitor_type.supports_domain_expiration() || !detect_domain_expiration_condition(expressions) {
            return None;
        }

        let hostname = DomainHostname::from_target(&monitor.target)?;

        self.reader.expires_at(&hostname, super::timeout(monitor)).await
    }
}
