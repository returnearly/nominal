//! PHP's loose value semantics, which Gatus-style conditions were written against...

use std::cmp::Ordering;

use serde_json::Value;

const WHITESPACE: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// PHP's `trim()` default character list.
pub(crate) fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
}

/// The value of a PHP numeric string (`is_numeric`), or `None` when it isn't one.
pub(crate) fn numeric_str(value: &str) -> Option<f64> {
    let value = value.trim_matches(WHITESPACE);
    let bytes = value.as_bytes();
    let mut i = 0;

    if matches!(bytes.first(), Some(b'+' | b'-')) {
        i += 1;
    }

    let integer_digits = count_digits(&bytes[i..]);
    i += integer_digits;
    let mut fraction_digits = 0;

    if bytes.get(i) == Some(&b'.') {
        i += 1;
        fraction_digits = count_digits(&bytes[i..]);
        i += fraction_digits;
    }

    if integer_digits + fraction_digits == 0 {
        return None;
    }

    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;

        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }

        let exponent_digits = count_digits(&bytes[i..]);

        if exponent_digits == 0 {
            return None;
        }

        i += exponent_digits;
    }

    if i != bytes.len() {
        return None;
    }

    value.parse().ok()
}

fn count_digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|byte| byte.is_ascii_digit()).count()
}

/// PHP's `(int)` cast of a numeric string, saturating like PHP does on overflow.
pub(crate) fn int_from_numeric(value: &str) -> Option<i64> {
    let trimmed = value.trim_matches(WHITESPACE);

    if let Ok(integer) = trimmed.parse::<i64>() {
        return Some(integer);
    }

    numeric_str(trimmed).map(|float| float as i64)
}

pub(crate) fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(string) => numeric_str(string).is_some(),
        _ => false,
    }
}

pub(crate) fn to_float(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(string) => numeric_str(string).unwrap_or(0.0),
        Value::Bool(true) => 1.0,
        _ => 0.0,
    }
}

pub(crate) fn to_bool(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(boolean) => *boolean,
        Value::Number(number) => number.as_f64().is_some_and(|float| float != 0.0),
        Value::String(string) => !string.is_empty() && string != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// PHP's `(string)` cast.
pub(crate) fn to_string(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".into(),
        Value::Number(number) => match (number.as_i64(), number.as_u64()) {
            (Some(integer), _) => integer.to_string(),
            (None, Some(unsigned)) => unsigned.to_string(),
            _ => float_to_string(number.as_f64().unwrap_or(0.0)),
        },
        Value::String(string) => string.clone(),
        Value::Array(_) | Value::Object(_) => "Array".into(),
    }
}

/// PHP formats floats in strings with `precision=14`, i.e. `%.14G`.
pub(crate) fn float_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NAN".into();
    }

    if value.is_infinite() {
        return if value > 0.0 { "INF".into() } else { "-INF".into() };
    }

    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }

    let formatted = format!("{value:.13e}");
    let (mantissa, exponent) = formatted.split_once('e').unwrap_or((&formatted, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if negative { "-" } else { "" };

    if !(-4..14).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };

        return format!("{sign}{first}.{rest}E{exponent_sign}{}", exponent.abs());
    }

    if exponent < 0 {
        let zeros = "0".repeat((-exponent - 1) as usize);

        return format!("{sign}0.{zeros}{digits}");
    }

    let point = exponent as usize + 1;

    if digits.len() <= point {
        format!("{sign}{digits}{}", "0".repeat(point - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..point], &digits[point..])
    }
}

/// PHP 8's `==` for scalars: numeric when both sides are numeric, otherwise string equality.
pub(crate) fn loose_equals(left: &Value, right: &Value) -> bool {
    if is_numeric(left) && is_numeric(right) {
        return to_float(left) == to_float(right);
    }

    to_string(left) == to_string(right)
}

/// PHP 8's `<=>`, or `None` when the values are unordered (NaN).
pub(crate) fn compare(left: &Value, right: &Value) -> Option<Ordering> {
    match (left, right) {
        (Value::Bool(_) | Value::Null, _) | (_, Value::Bool(_) | Value::Null) => {
            Some(to_bool(left).cmp(&to_bool(right)))
        }
        (Value::Number(a), Value::Number(b)) => match (a.as_i64(), b.as_i64()) {
            (Some(a), Some(b)) => Some(a.cmp(&b)),
            _ => to_float(left).partial_cmp(&to_float(right)),
        },
        (Value::Number(_), Value::String(string)) => match numeric_str(string) {
            Some(number) => to_float(left).partial_cmp(&number),
            None => Some(to_string(left).as_bytes().cmp(string.as_bytes())),
        },
        (Value::String(string), Value::Number(_)) => match numeric_str(string) {
            Some(number) => number.partial_cmp(&to_float(right)),
            None => Some(string.as_bytes().cmp(to_string(right).as_bytes())),
        },
        (Value::String(a), Value::String(b)) => match (numeric_str(a), numeric_str(b)) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => Some(a.as_bytes().cmp(b.as_bytes())),
        },
        (Value::Array(_) | Value::Object(_), Value::Array(_) | Value::Object(_)) => {
            Some(collection_len(left).cmp(&collection_len(right)))
        }
        (Value::Array(_) | Value::Object(_), _) => Some(Ordering::Greater),
        (_, Value::Array(_) | Value::Object(_)) => Some(Ordering::Less),
    }
}

fn collection_len(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.len(),
        Value::Object(map) => map.len(),
        _ => 0,
    }
}
