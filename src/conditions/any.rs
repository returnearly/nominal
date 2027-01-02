use std::fmt;

use super::Operand;

/// An `any(a, b, ...)` operand that equals a value when any candidate does.
#[derive(Clone, Debug, PartialEq)]
pub struct AnyValue {
    pub values: Vec<Operand>,
}

impl AnyValue {
    pub fn new(values: Vec<Operand>) -> Self {
        Self { values }
    }

    pub fn contains(&self, value: &Operand) -> bool {
        self.values.iter().any(|candidate| value.loose_equals(candidate))
    }
}

impl fmt::Display for AnyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let values: Vec<String> = self.values.iter().map(Operand::to_php_string).collect();

        write!(f, "any({})", values.join(", "))
    }
}
