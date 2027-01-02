//! Gatus-style condition expressions evaluated against what a probe observed.

mod any;
mod context;
mod duration;
mod evaluator;
mod json_path;
mod pattern;
pub(crate) mod php;

pub use any::AnyValue;
pub use context::CheckContext;
pub use duration::Duration;
pub use evaluator::{ConditionEvaluator, ConditionOutcome, Operand, split_expression};
pub use json_path::JsonPath;
pub use pattern::PatternValue;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConditionError {
    /// The expression itself is malformed, like PHP's `InvalidConditionException`.
    #[error("{0}")]
    Invalid(String),
    /// A `[BODY]` path doesn't exist in the response, which fails the condition rather than erroring.
    #[error("Unresolved path [{0}].")]
    UnresolvedPath(String),
}
