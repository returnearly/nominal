use std::cmp::Ordering;

use serde_json::Value;

use super::{AnyValue, CheckContext, ConditionError, Duration, JsonPath, PatternValue, php};
use crate::models::ConditionResult;

const OPERATORS: [&str; 6] = ["==", "!=", "<=", ">=", "<", ">"];

/// One side of a condition after evaluation.
#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Value(Value),
    Pattern(PatternValue),
    Any(AnyValue),
}

impl Operand {
    pub fn to_php_string(&self) -> String {
        match self {
            Self::Value(value) => php::to_string(value),
            Self::Pattern(pattern) => pattern.to_string(),
            Self::Any(any) => any.to_string(),
        }
    }

    pub(crate) fn loose_equals(&self, other: &Operand) -> bool {
        match (self, other) {
            (Self::Value(left), Self::Value(right)) => php::loose_equals(left, right),
            _ => self.to_php_string() == other.to_php_string(),
        }
    }

    fn as_value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            other => Value::String(other.to_php_string()),
        }
    }
}

impl From<Value> for Operand {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

/// The result of evaluating one condition expression.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionOutcome {
    pub expression: String,
    pub passed: bool,
    pub actual: Operand,
}

impl ConditionOutcome {
    /// The stored shape PHP writes from `ConditionOutcome::toArray()`.
    pub fn to_result(&self) -> ConditionResult {
        let actual = match &self.actual {
            Operand::Pattern(_) | Operand::Any(_) => Value::String(self.actual.to_php_string()),
            Operand::Value(Value::Bool(passed)) => Value::String(passed.to_string()),
            Operand::Value(value) => value.clone(),
        };

        ConditionResult {
            expression: self.expression.clone(),
            passed: self.passed,
            actual,
        }
    }
}

/// Evaluates Gatus-style condition expressions like `[STATUS] == 200` against a [`CheckContext`].
pub struct ConditionEvaluator;

impl ConditionEvaluator {
    pub fn evaluate_all(
        expressions: &[String],
        context: &CheckContext,
    ) -> Result<Vec<ConditionOutcome>, ConditionError> {
        expressions
            .iter()
            .map(|expression| Self::evaluate(expression, context))
            .collect()
    }

    /// Whether every outcome passed, requiring at least one outcome.
    pub fn all_passed(outcomes: &[ConditionOutcome]) -> bool {
        !outcomes.is_empty() && outcomes.iter().all(|outcome| outcome.passed)
    }

    /// Checks that an expression can be evaluated, whatever the response holds.
    pub fn validate(expression: &str) -> Result<(), ConditionError> {
        let expression = php::trim(expression);

        if expression.is_empty() {
            return Err(ConditionError::Invalid("Condition expression cannot be empty.".into()));
        }

        let (left, operator, right) = split(expression)?;
        let context = CheckContext {
            body: Value::Object(serde_json::Map::new()),
            ..CheckContext::default()
        };
        let side = |side: &str| match evaluate_side(side, &context) {
            Err(ConditionError::UnresolvedPath(_)) => Ok(Operand::Value(Value::Null)),
            other => other,
        };

        compare(&side(left)?, operator, &side(right)?).map(drop)
    }

    pub fn evaluate(expression: &str, context: &CheckContext) -> Result<ConditionOutcome, ConditionError> {
        let expression = php::trim(expression);

        if expression.is_empty() {
            return Err(ConditionError::Invalid("Condition expression cannot be empty.".into()));
        }

        let (left, operator, right) = split(expression)?;

        let evaluated = evaluate_side(left, context).and_then(|left| {
            let right = evaluate_side(right, context)?;
            let passed = compare(&left, operator, &right)?;

            Ok((left, passed))
        });

        match evaluated {
            Ok((actual, passed)) => Ok(ConditionOutcome {
                expression: expression.to_string(),
                passed,
                actual,
            }),
            Err(ConditionError::UnresolvedPath(_)) => Ok(ConditionOutcome {
                expression: expression.to_string(),
                passed: false,
                actual: Operand::Value(Value::Null),
            }),
            Err(error) => Err(error),
        }
    }
}

/// Splits an expression into its left side, comparator, and right side.
pub fn split_expression(expression: &str) -> Result<(&str, &'static str, &str), ConditionError> {
    split(expression)
}

fn split(expression: &str) -> Result<(&str, &'static str, &str), ConditionError> {
    let bytes = expression.as_bytes();
    let mut depth = 0i32;

    for i in 0..bytes.len() {
        match bytes[i] {
            b'(' => {
                depth += 1;
                continue;
            }
            b')' => {
                depth -= 1;
                continue;
            }
            _ if depth != 0 => continue,
            _ => {}
        }

        if let Some(operator) = OPERATORS
            .iter()
            .find(|operator| bytes[i..].starts_with(operator.as_bytes()))
        {
            return Ok((
                php::trim(&expression[..i]),
                operator,
                php::trim(&expression[i + operator.len()..]),
            ));
        }
    }

    Err(ConditionError::Invalid(format!(
        "Missing comparator in [{expression}]."
    )))
}

fn evaluate_side(side: &str, context: &CheckContext) -> Result<Operand, ConditionError> {
    let side = php::trim(side);

    if side.is_empty() {
        return Err(ConditionError::Invalid("Empty condition side.".into()));
    }

    if let Some(inner) = function_argument(side, "len(") {
        return Ok(length(&evaluate_side(inner, context)?));
    }

    if let Some(inner) = function_argument(side, "has(") {
        return match evaluate_side(inner, context) {
            Ok(_) => Ok(Value::Bool(true).into()),
            Err(ConditionError::UnresolvedPath(_)) => Ok(Value::Bool(false).into()),
            Err(error) => Err(error),
        };
    }

    if let Some(inner) = function_argument(side, "pat(") {
        return Ok(Operand::Pattern(PatternValue::new(inner)));
    }

    if let Some(inner) = function_argument(side, "any(") {
        let values = split_arguments(inner)
            .into_iter()
            .map(|part| evaluate_side(part, context))
            .collect::<Result<_, _>>()?;

        return Ok(Operand::Any(AnyValue::new(values)));
    }

    if side.starts_with('[') {
        return resolve_placeholder(side, context).map(Operand::Value);
    }

    Ok(Operand::Value(parse_literal(side)))
}

fn function_argument<'a>(side: &'a str, prefix: &str) -> Option<&'a str> {
    side.strip_prefix(prefix)?.strip_suffix(')')
}

fn resolve_placeholder(token: &str, context: &CheckContext) -> Result<Value, ConditionError> {
    let invalid = || ConditionError::Invalid(format!("Invalid placeholder [{token}]."));
    let end = token.find(']').ok_or_else(invalid)?;
    let name = &token[1..end];
    let path = &token[end + 1..];

    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_uppercase() || byte == b'_') || path.contains('\n') {
        return Err(invalid());
    }

    let optional = |value: Option<i64>| value.map_or(Value::Null, Value::from);
    let string = |value: &Option<String>| value.clone().map_or(Value::Null, Value::String);

    Ok(match name {
        "STATUS" => optional(context.status),
        "RESPONSE_TIME" => optional(context.response_time_ms),
        "IP" => string(&context.ip),
        "CONNECTED" => Value::Bool(context.connected),
        "CERTIFICATE_EXPIRATION" => optional(context.certificate_expiration_seconds),
        "DOMAIN_EXPIRATION" => optional(context.domain_expiration_seconds),
        "DNS_RCODE" => string(&context.dns_rcode),
        "BODY" => resolve_body(path, context)?,
        "REDIRECT" => string(&context.redirect_url),
        _ => return Err(ConditionError::Invalid(format!("Unknown placeholder [{name}]."))),
    })
}

fn resolve_body(path: &str, context: &CheckContext) -> Result<Value, ConditionError> {
    if path.is_empty() {
        return Ok(context
            .raw_body
            .clone()
            .map_or_else(|| context.body.clone(), Value::String));
    }

    if !path.starts_with(['.', '[']) {
        return Err(ConditionError::Invalid(format!("Invalid body path [{path}].")));
    }

    if !matches!(context.body, Value::Array(_) | Value::Object(_)) {
        return Err(ConditionError::UnresolvedPath(path.to_string()));
    }

    JsonPath::get(&context.body, path.trim_start_matches('.'))
}

fn parse_literal(value: &str) -> Value {
    match value {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        "null" => return Value::Null,
        _ => {}
    }

    if let Some(seconds) = Duration::parse(value) {
        return Value::from(seconds);
    }

    if let Some(number) = php::numeric_str(value) {
        if value.contains('.') {
            if let Some(number) = serde_json::Number::from_f64(number) {
                return Value::Number(number);
            }
        } else if let Some(integer) = php::int_from_numeric(value) {
            return Value::from(integer);
        }
    }

    let quoted = |quote: char| value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote);

    if quoted('"') || quoted('\'') {
        return Value::String(value[1..value.len() - 1].to_string());
    }

    Value::String(value.to_string())
}

fn compare(left: &Operand, operator: &str, right: &Operand) -> Result<bool, ConditionError> {
    let equality = |matched: bool, kind: &str| match operator {
        "==" => Ok(matched),
        "!=" => Ok(!matched),
        _ => Err(ConditionError::Invalid(format!("{kind}() only supports == and !=."))),
    };

    match (left, right) {
        (_, Operand::Any(any)) => return equality(any.contains(left), "any"),
        (Operand::Any(any), _) => return equality(any.contains(right), "any"),
        (_, Operand::Pattern(pattern)) => return equality(pattern.matches(&left.to_php_string()), "pat"),
        (Operand::Pattern(pattern), _) => return equality(pattern.matches(&right.to_php_string()), "pat"),
        _ => {}
    }

    let (left, right) = (left.as_value(), right.as_value());

    if matches!(operator, "<" | "<=" | ">" | ">=") {
        if left.is_null() || right.is_null() {
            return Ok(false);
        }

        let Some(ordering) = php::compare(&left, &right) else {
            return Ok(false);
        };

        return Ok(match operator {
            "<" => ordering == Ordering::Less,
            "<=" => ordering != Ordering::Greater,
            ">" => ordering == Ordering::Greater,
            _ => ordering != Ordering::Less,
        });
    }

    let equal = php::loose_equals(&left, &right);

    Ok(if operator == "==" { equal } else { !equal })
}

fn length(value: &Operand) -> Operand {
    let length = match value {
        Operand::Value(Value::Array(items)) => items.len(),
        Operand::Value(Value::Object(map)) => map.len(),
        other => other.to_php_string().len(),
    };

    Operand::Value(Value::from(length))
}

fn split_arguments(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;

    for (i, byte) in inner.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(php::trim(&inner[start..i]));
                start = i + 1;
            }
            _ => {}
        }
    }

    parts.push(php::trim(&inner[start..]));
    parts.retain(|part| !part.is_empty());

    parts
}
