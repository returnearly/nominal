use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

use super::ProbeError;

/// A decoded RESP reply. Simple and bulk strings are both strings, like the PHP client returns them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RespValue {
    Null,
    String(String),
    Integer(i64),
    Array(Vec<RespValue>),
}

impl RespValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(string) => Some(string),
            _ => None,
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::String(string) => Value::String(string.clone()),
            Self::Integer(integer) => Value::from(*integer),
            Self::Array(items) => Value::Array(items.iter().map(Self::to_json).collect()),
        }
    }
}

/// Encodes commands and decodes replies in the Redis serialization protocol (RESP2).
pub struct RedisProtocol;

impl RedisProtocol {
    pub fn encode<S: AsRef<str>>(arguments: &[S]) -> Vec<u8> {
        let mut payload = format!("*{}\r\n", arguments.len()).into_bytes();

        for argument in arguments {
            let argument = argument.as_ref();
            payload.extend(format!("${}\r\n{argument}\r\n", argument.len()).into_bytes());
        }

        payload
    }

    pub fn decode<'a, R>(stream: &'a mut R) -> Pin<Box<dyn Future<Output = Result<RespValue, ProbeError>> + Send + 'a>>
    where
        R: AsyncBufRead + Unpin + Send + ?Sized,
    {
        Box::pin(async move {
            let line = read_line(stream).await?;

            let Some(prefix) = line.chars().next() else {
                return Err(ProbeError::new("Empty Redis response."));
            };

            let payload = &line[prefix.len_utf8()..];

            match prefix {
                '+' => Ok(RespValue::String(payload.to_string())),
                '-' => Err(ProbeError::new(payload)),
                ':' => Ok(RespValue::Integer(php_int(payload))),
                '$' => read_bulk(stream, php_int(payload)).await,
                '*' => {
                    let count = php_int(payload);
                    let mut items = Vec::new();

                    for _ in 0..count.max(0) {
                        items.push(Self::decode(stream).await?);
                    }

                    Ok(RespValue::Array(items))
                }
                other => Err(ProbeError::new(format!("Unexpected Redis response prefix [{other}]."))),
            }
        })
    }

    /// Parse an `INFO` reply into its `key:value` pairs, in order.
    pub fn parse_info(info: &str) -> Vec<(String, String)> {
        let mut values: Vec<(String, String)> = Vec::new();

        for line in info.split("\r\n").flat_map(|line| line.split(['\n', '\r'])) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let Some((key, value)) = line.split_once(':') else {
                continue;
            };

            match values.iter_mut().find(|(existing, _)| existing == key) {
                Some(entry) => entry.1 = value.to_string(),
                None => values.push((key.to_string(), value.to_string())),
            }
        }

        values
    }

    /// Split a command on spaces, honoring double quotes like PHP's `str_getcsv($command, ' ', '"', '')`.
    pub fn tokenize(command: &str) -> Vec<String> {
        let chars: Vec<char> = command.trim().chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;

        while i <= chars.len() {
            let mut token = String::new();

            if chars.get(i) == Some(&'"') {
                i += 1;

                while i < chars.len() {
                    if chars[i] == '"' {
                        if chars.get(i + 1) == Some(&'"') {
                            token.push('"');
                            i += 2;
                            continue;
                        }

                        i += 1;
                        break;
                    }

                    token.push(chars[i]);
                    i += 1;
                }
            }

            while i < chars.len() && chars[i] != ' ' {
                token.push(chars[i]);
                i += 1;
            }

            if !token.is_empty() {
                tokens.push(token);
            }

            i += 1;
        }

        tokens
    }
}

/// PHP's `(int)` cast of a protocol length or integer, which reads leading digits and ignores the rest.
fn php_int(value: &str) -> i64 {
    let value = value.trim_start();
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value.strip_prefix('+').unwrap_or(value)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

    digits.parse::<i64>().map_or(0, |number| sign * number)
}

async fn read_line<R>(stream: &mut R) -> Result<String, ProbeError>
where
    R: AsyncBufRead + Unpin + ?Sized,
{
    let mut line = Vec::new();
    let read = stream
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| ProbeError::new("Redis connection closed."))?;

    if read == 0 {
        return Err(ProbeError::new("Redis connection closed."));
    }

    while matches!(line.last(), Some(b'\r' | b'\n')) {
        line.pop();
    }

    Ok(String::from_utf8_lossy(&line).into_owned())
}

async fn read_bulk<R>(stream: &mut R, length: i64) -> Result<RespValue, ProbeError>
where
    R: AsyncBufRead + Unpin + ?Sized,
{
    let Ok(length) = usize::try_from(length) else {
        return Ok(RespValue::Null);
    };

    let mut body = vec![0u8; length + 2];

    stream
        .read_exact(&mut body)
        .await
        .map_err(|_| ProbeError::new("Redis connection closed."))?;
    body.truncate(length);

    Ok(RespValue::String(String::from_utf8_lossy(&body).into_owned()))
}
