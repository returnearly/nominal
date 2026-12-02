use async_graphql::{InputValueError, InputValueResult, Scalar, ScalarType, Value};
use laravel::time::Timestamp;
use laravel::time::civil;
use laravel::time::tz::TimeZone;

/// Lighthouse's `DateTime`: `Y-m-d H:i:s` in UTC, the application's timezone. Input also
/// accepts RFC 3339.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime(pub Timestamp);

pub const FORMAT: &str = "%Y-%m-%d %H:%M:%S";

impl DateTime {
    pub fn parse(value: &str) -> Option<Timestamp> {
        let value = value.trim();

        if let Ok(local) = civil::DateTime::strptime(FORMAT, value) {
            return TimeZone::UTC.to_timestamp(local).ok();
        }

        value.parse::<Timestamp>().ok()
    }
}

#[Scalar(name = "DateTime")]
impl ScalarType for DateTime {
    fn parse(value: Value) -> InputValueResult<Self> {
        let Value::String(text) = &value else {
            return Err(InputValueError::expected_type(value));
        };

        Self::parse(text)
            .map(DateTime)
            .ok_or_else(|| InputValueError::custom(format!("Invalid DateTime: {text}")))
    }

    fn to_value(&self) -> Value {
        Value::String(self.0.strftime(FORMAT).to_string())
    }
}

impl From<Timestamp> for DateTime {
    fn from(value: Timestamp) -> Self {
        Self(value)
    }
}

pub fn date(value: Option<Timestamp>) -> Option<DateTime> {
    value.map(DateTime)
}
