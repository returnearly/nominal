use serde_json::Value;

use super::{ConditionError, php};

/// Resolves dotted and indexed paths such as `user.name` or `data[0].id` within a decoded JSON body.
pub struct JsonPath;

impl JsonPath {
    pub fn get(data: &Value, path: &str) -> Result<Value, ConditionError> {
        let unresolved = || ConditionError::UnresolvedPath(path.to_string());
        let mut current = data;

        for segment in Self::segments(path)? {
            current = match current {
                Value::Object(map) => {
                    let key = php::int_from_numeric(&segment)
                        .filter(|_| php::numeric_str(&segment).is_some())
                        .map(|index| index.to_string())
                        .filter(|key| map.contains_key(key))
                        .unwrap_or(segment);

                    map.get(&key).ok_or_else(unresolved)?
                }
                Value::Array(items) => php::numeric_str(&segment)
                    .and_then(|_| php::int_from_numeric(&segment))
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| items.get(index))
                    .ok_or_else(unresolved)?,
                _ => return Err(unresolved()),
            };
        }

        Ok(current.clone())
    }

    fn segments(path: &str) -> Result<Vec<String>, ConditionError> {
        let mut segments = Vec::new();
        let mut buffer = String::new();
        let mut rest = path;

        while let Some(character) = rest.chars().next() {
            match character {
                '.' => {
                    if !buffer.is_empty() {
                        segments.push(std::mem::take(&mut buffer));
                    }
                    rest = &rest[1..];
                }
                '[' => {
                    if !buffer.is_empty() {
                        segments.push(std::mem::take(&mut buffer));
                    }

                    let end = rest
                        .find(']')
                        .ok_or_else(|| ConditionError::Invalid(format!("Unclosed index in JSON path [{path}].")))?;

                    segments.push(rest[1..end].to_string());
                    rest = &rest[end + 1..];
                }
                other => {
                    buffer.push(other);
                    rest = &rest[other.len_utf8()..];
                }
            }
        }

        if !buffer.is_empty() {
            segments.push(buffer);
        }

        Ok(segments)
    }
}
