use laravel::time::Timestamp;

use super::LookupDomainExpiration;
use crate::conditions::{CheckContext, ConditionError, ConditionEvaluator, ConditionOutcome};
use crate::models::Monitor;

/// The verdict for one check: per-condition outcomes, overall success, and the failure message.
#[derive(Clone, Debug)]
pub struct Evaluation {
    pub outcomes: Vec<ConditionOutcome>,
    pub success: bool,
    pub message: Option<String>,
    pub domain_expires_at: Option<Timestamp>,
}

/// Evaluates a monitor's conditions against what a probe observed, applying the default rules when it has none.
#[derive(Clone)]
pub struct EvaluateCheckConditions {
    domains: LookupDomainExpiration,
}

impl EvaluateCheckConditions {
    pub fn new(domains: LookupDomainExpiration) -> Self {
        Self { domains }
    }

    pub async fn handle(
        &self,
        monitor: &Monitor,
        expressions: &[String],
        mut context: CheckContext,
        error: Option<String>,
    ) -> Evaluation {
        let domain_expires_at = self.domains.handle(monitor, expressions).await;
        context.domain_expiration_seconds = super::seconds_until(domain_expires_at);

        let (outcomes, invalid) = match ConditionEvaluator::evaluate_all(expressions, &context) {
            Ok(outcomes) => (outcomes, None),
            Err(ConditionError::Invalid(message) | ConditionError::UnresolvedPath(message)) => (Vec::new(), Some(message)),
        };

        let success = if invalid.is_some() {
            false
        } else if expressions.is_empty() {
            context.connected && context.status.is_none_or(|status| status < 400)
        } else {
            ConditionEvaluator::all_passed(&outcomes)
        };

        let message = error.or_else(|| {
            if success {
                return None;
            }

            if let Some(invalid) = invalid {
                return Some(format!("Invalid condition: {invalid}"));
            }

            Some(
                outcomes
                    .iter()
                    .find(|outcome| !outcome.passed)
                    .map_or_else(|| "Check failed.".to_string(), |outcome| format!("Condition failed: {}", outcome.expression)),
            )
        });

        Evaluation {
            outcomes,
            success,
            message,
            domain_expires_at,
        }
    }
}
