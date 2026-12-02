use std::str::FromStr;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::TryStreamExt;
use serde_json::Value;
use sqlx::mysql::{MySqlConnectOptions, MySqlConnection, MySqlRow, MySqlSslMode};
use sqlx::postgres::{PgConnectOptions, PgConnection, PgRow, PgSslMode, PgValueFormat};
use sqlx::types::time::{Date, OffsetDateTime, PrimitiveDateTime, Time};
use sqlx::types::{BigDecimal, JsonValue, Uuid};
use sqlx::{AssertSqlSafe, Column, ConnectOptions, Connection, Either, Executor, Row, TypeInfo, ValueRef};

use super::payload::Payload;
use super::proxy_tunnel::resolve_ipv4;
use super::socket::lossy;
use super::url_parts::is_ip;
use super::{DatabaseUrl, ProbeError, SocketOutcome, elapsed_ms, strip_os_error};
use crate::enums::IpFamily;

/// Connects to a database from its URL and reports what it found, optionally running the monitor's command.
#[async_trait]
pub trait DatabaseTransport: Send + Sync {
    async fn connect(
        &self,
        url: &DatabaseUrl,
        timeout: Duration,
        family: IpFamily,
        verify_tls: bool,
        command: Option<&str>,
        proxy_url: Option<&str>,
    ) -> SocketOutcome;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SqlxMysqlTransport;

#[derive(Clone, Copy, Debug, Default)]
pub struct SqlxPostgresTransport;

#[async_trait]
impl DatabaseTransport for SqlxMysqlTransport {
    async fn connect(
        &self,
        url: &DatabaseUrl,
        timeout: Duration,
        _family: IpFamily,
        verify_tls: bool,
        command: Option<&str>,
        _proxy_url: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();

        let inspected = within(timeout, async {
            let mut connection = mysql_options(url, verify_tls).connect().await.map_err(sql_error)?;
            let payload = inspect_mysql(&mut connection, url, command).await;
            let _ = connection.close().await;

            payload
        })
        .await;

        finish(started, url, inspected).await
    }
}

#[async_trait]
impl DatabaseTransport for SqlxPostgresTransport {
    async fn connect(
        &self,
        url: &DatabaseUrl,
        timeout: Duration,
        _family: IpFamily,
        verify_tls: bool,
        command: Option<&str>,
        _proxy_url: Option<&str>,
    ) -> SocketOutcome {
        let started = Instant::now();

        let inspected = within(timeout, async {
            let mut connection = postgres_options(url, verify_tls)?.connect().await.map_err(sql_error)?;
            let payload = inspect_postgres(&mut connection, url, command).await;
            let _ = connection.close().await;

            payload
        })
        .await;

        finish(started, url, inspected).await
    }
}

fn mysql_options(url: &DatabaseUrl, verify_tls: bool) -> MySqlConnectOptions {
    let ssl_mode = match (url.uses_tls(), verify_tls) {
        (false, _) => MySqlSslMode::Disabled,
        (true, true) => MySqlSslMode::VerifyIdentity,
        (true, false) => MySqlSslMode::Required,
    };

    let mut options = MySqlConnectOptions::new()
        .host(&url.host)
        .port(url.port)
        .charset("utf8mb4")
        .ssl_mode(ssl_mode)
        .username(url.user.as_deref().unwrap_or_default())
        .disable_statement_logging();

    if let Some(password) = &url.password {
        options = options.password(password);
    }

    if let Some(database) = &url.database {
        options = options.database(database);
    }

    options
}

fn postgres_options(url: &DatabaseUrl, verify_tls: bool) -> Result<PgConnectOptions, ProbeError> {
    let ssl_mode = url.ssl_mode(verify_tls);
    let ssl_mode = PgSslMode::from_str(&ssl_mode)
        .map_err(|_| ProbeError::new(format!("Invalid sslmode value: \"{ssl_mode}\"")))?;

    let mut options = PgConnectOptions::new_without_pgpass()
        .host(&url.host)
        .port(url.port)
        .database(url.database.as_deref().unwrap_or("postgres"))
        .ssl_mode(ssl_mode)
        .disable_statement_logging();

    if let Some(user) = &url.user {
        options = options.username(user);
    }

    if let Some(password) = &url.password {
        options = options.password(password);
    }

    Ok(options)
}

async fn inspect_mysql(
    connection: &mut MySqlConnection,
    url: &DatabaseUrl,
    command: Option<&str>,
) -> Result<Payload, ProbeError> {
    if let Some(command) = command {
        return Ok(Payload::object([("result", mysql::run(connection, command).await?)]));
    }

    let version = mysql::scalar(&mut *connection, "SELECT VERSION()").await?;
    let mut entries = vec![("version".to_string(), Payload::Value(version))];

    if let Some(database) = &url.database {
        let tables = mysql::column(&mut *connection, "SHOW TABLES").await?;
        entries.push(("database".into(), Payload::Value(Value::String(database.clone()))));
        entries.push(("tables".into(), Payload::Value(tables)));
    }

    Ok(Payload::Object(entries))
}

async fn inspect_postgres(
    connection: &mut PgConnection,
    url: &DatabaseUrl,
    command: Option<&str>,
) -> Result<Payload, ProbeError> {
    if let Some(command) = command {
        return Ok(Payload::object([("result", postgres::run(connection, command).await?)]));
    }

    let version = postgres::scalar(&mut *connection, "SELECT version()").await?;
    let mut entries = vec![("version".to_string(), Payload::Value(version))];

    if let Some(database) = &url.database {
        let tables = postgres::column(
            &mut *connection,
            "SELECT tablename FROM pg_catalog.pg_tables WHERE schemaname = 'public' ORDER BY tablename",
        )
        .await?;
        entries.push(("database".into(), Payload::Value(Value::String(database.clone()))));
        entries.push(("tables".into(), Payload::Value(tables)));
    }

    Ok(Payload::Object(entries))
}

macro_rules! queries {
    ($module:ident, $connection:ty, $database:ty, $decode:path) => {
        mod $module {
            use super::*;

            /// Run the monitor's statement, shaped like PHP's: `{rowCount}` for no rows, the row for one, or all rows.
            pub(super) async fn run(connection: &mut $connection, sql: &str) -> Result<Payload, ProbeError> {
                let query = sqlx::query::<$database>(AssertSqlSafe(sql.to_string()));
                let mut stream = connection.fetch_many(query);
                let mut rows = Vec::new();
                let mut row_count = 0;

                while let Some(step) = stream.try_next().await.map_err(sql_error)? {
                    match step {
                        Either::Left(result) => row_count += result.rows_affected(),
                        Either::Right(row) => rows.push(row_payload(&row, $decode)),
                    }
                }

                Ok(match rows.len() {
                    0 => Payload::object([("rowCount", Payload::Value(Value::from(row_count)))]),
                    1 => rows.remove(0),
                    _ => Payload::Array(rows),
                })
            }

            pub(super) async fn scalar(connection: &mut $connection, sql: &'static str) -> Result<Value, ProbeError> {
                let row = connection
                    .fetch_optional(sqlx::query::<$database>(sql))
                    .await
                    .map_err(sql_error)?;

                Ok(row
                    .and_then(|row| row.try_get::<Option<String>, _>(0).ok().flatten())
                    .map_or(Value::Null, Value::String))
            }

            pub(super) async fn column(connection: &mut $connection, sql: &'static str) -> Result<Value, ProbeError> {
                let rows = connection
                    .fetch_all(sqlx::query::<$database>(sql))
                    .await
                    .map_err(sql_error)?;

                Ok(Value::Array(
                    rows.iter()
                        .map(|row| {
                            row.try_get::<String, _>(0)
                                .or_else(|_| row.try_get::<Vec<u8>, _>(0).map(|bytes| lossy(&bytes)))
                                .map_or(Value::Null, Value::String)
                        })
                        .collect(),
                ))
            }
        }
    };
}

queries!(mysql, MySqlConnection, sqlx::MySql, mysql_value);
queries!(postgres, PgConnection, sqlx::Postgres, postgres_value);

fn row_payload<R: Row>(row: &R, decode: fn(&R, usize) -> Value) -> Payload {
    Payload::Object(
        row.columns()
            .iter()
            .enumerate()
            .map(|(index, column)| (column.name().to_string(), Payload::Value(decode(row, index))))
            .collect(),
    )
}

macro_rules! decode_first {
    ($row:expr, $index:expr, $($ty:ty => $map:expr),+ $(,)?) => {
        $(
            if let Ok(value) = $row.try_get::<Option<$ty>, _>($index) {
                return value.map_or(Value::Null, $map);
            }
        )+
    };
}

/// Decode a MySQL column into the JSON PHP's PDO would produce with native prepares.
fn mysql_value(row: &MySqlRow, index: usize) -> Value {
    decode_first!(row, index,
        i64 => Value::from,
        u64 => Value::from,
        f64 => float,
        f32 => |value| float(f64::from(value)),
        BigDecimal => |value| Value::String(value.to_plain_string()),
        PrimitiveDateTime => |value| Value::String(datetime(value)),
        OffsetDateTime => |value| Value::String(datetime(PrimitiveDateTime::new(value.date(), value.time()))),
        Date => |value| Value::String(date(value)),
        Time => |value| Value::String(time(value)),
        JsonValue => |value| Value::String(value.to_string()),
        String => Value::String,
        Vec<u8> => |value| Value::String(lossy(&value)),
    );

    Value::Null
}

/// Decode a PostgreSQL column into the JSON PHP's PDO would produce.
fn postgres_value(row: &PgRow, index: usize) -> Value {
    if let Some(json) = postgres_json_text(row, index) {
        return json;
    }

    decode_first!(row, index,
        bool => Value::Bool,
        i16 => Value::from,
        i32 => Value::from,
        i64 => Value::from,
        f32 => |value| float(f64::from(value)),
        f64 => float,
        BigDecimal => |value| Value::String(postgres_numeric(row, index, &value)),
        String => Value::String,
        Uuid => |value| Value::String(value.to_string()),
        JsonValue => |value| Value::String(value.to_string()),
        PrimitiveDateTime => |value| Value::String(datetime(value)),
        OffsetDateTime => |value| Value::String(format!("{}+00", datetime(PrimitiveDateTime::new(value.date(), value.time())))),
        Date => |value| Value::String(date(value)),
        Time => |value| Value::String(time(value)),
        Vec<u8> => |value| Value::String(lossy(&value)),
    );

    Value::Null
}

/// JSON and JSONB columns as the server's own text, which is what PDO returns (`{"x": 1}` for JSONB).
fn postgres_json_text(row: &PgRow, index: usize) -> Option<Value> {
    let name = row.columns().get(index)?.type_info().name();
    let skip = match name {
        "JSON" => 0,
        "JSONB" => 1,
        _ => return None,
    };

    let raw = row.try_get_raw(index).ok()?;

    if raw.is_null() {
        return Some(Value::Null);
    }

    let bytes = raw.as_bytes().ok()?;

    match raw.format() {
        PgValueFormat::Binary => Some(Value::String(lossy(bytes.get(skip..)?))),
        PgValueFormat::Text => Some(Value::String(lossy(bytes))),
    }
}

/// Render NUMERIC with its display scale, as Postgres's text output does (`1.50`, not `1.5000`).
fn postgres_numeric(row: &PgRow, index: usize, value: &BigDecimal) -> String {
    let scale = row
        .try_get_raw(index)
        .ok()
        .filter(|raw| raw.format() == PgValueFormat::Binary)
        .and_then(|raw| raw.as_bytes().ok())
        .and_then(|bytes| bytes.get(6..8).map(|scale| u16::from_be_bytes([scale[0], scale[1]])));

    match scale {
        Some(scale) => value.with_scale(i64::from(scale)).to_plain_string(),
        None => value.to_plain_string(),
    }
}

fn float(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

fn date(value: Date) -> String {
    format!("{:04}-{:02}-{:02}", value.year(), u8::from(value.month()), value.day())
}

fn time(value: Time) -> String {
    let base = format!("{:02}:{:02}:{:02}", value.hour(), value.minute(), value.second());

    match value.microsecond() {
        0 => base,
        micros => format!("{base}.{micros:06}"),
    }
}

fn datetime(value: PrimitiveDateTime) -> String {
    format!("{} {}", date(value.date()), time(value.time()))
}

async fn within<F>(timeout: Duration, future: F) -> Result<Payload, ProbeError>
where
    F: Future<Output = Result<Payload, ProbeError>>,
{
    tokio::time::timeout(timeout, future)
        .await
        .unwrap_or_else(|_| Err(ProbeError::new("Connection timed out")))
}

async fn finish(started: Instant, url: &DatabaseUrl, inspected: Result<Payload, ProbeError>) -> SocketOutcome {
    match inspected {
        Ok(payload) => SocketOutcome::ok(
            elapsed_ms(started),
            resolved_ip(&url.host).await,
            Some(payload.encode()),
        ),
        Err(error) => SocketOutcome::failed(Some(elapsed_ms(started)), error.0, None),
    }
}

/// The address PDO would report, which like `gethostbyname()` is only ever IPv4 for hostnames.
async fn resolved_ip(host: &str) -> Option<String> {
    if is_ip(host) {
        return Some(host.to_string());
    }

    resolve_ipv4(host).await.map(|ip| ip.to_string())
}

fn sql_error(error: sqlx::Error) -> ProbeError {
    let message = match &error {
        sqlx::Error::Database(database) => database.message().to_string(),
        other => other.to_string(),
    };

    ProbeError::new(strip_os_error(&message))
}
