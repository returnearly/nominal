use super::ConditionError;

/// Converts Gatus duration literals such as `48h` or `50ms` to whole seconds.
pub struct Duration;

impl Duration {
    pub fn to_seconds(amount: i64, unit: &str) -> Result<i64, ConditionError> {
        match unit {
            "ms" => Ok((amount.saturating_add(999) / 1000).max(1)),
            "s" => Ok(amount),
            "m" => Ok(amount.saturating_mul(60)),
            "h" => Ok(amount.saturating_mul(3600)),
            "d" => Ok(amount.saturating_mul(86400)),
            _ => Err(ConditionError::Invalid(format!("Unknown duration unit [{unit}]."))),
        }
    }

    /// Parse a literal matching `^(\d+)(ms|s|m|h|d)$` into seconds.
    pub fn parse(literal: &str) -> Option<i64> {
        let (digits, unit) = match literal.strip_suffix("ms") {
            Some(digits) => (digits, "ms"),
            None => {
                let unit = literal.get(literal.len().checked_sub(1)?..)?;

                if !matches!(unit, "s" | "m" | "h" | "d") {
                    return None;
                }

                (&literal[..literal.len() - 1], unit)
            }
        };

        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        let amount = digits.parse().unwrap_or(i64::MAX);

        Self::to_seconds(amount, unit).ok()
    }
}
