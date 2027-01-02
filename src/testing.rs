use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    unrefreshed().refresh_database()
}

/// The test application without a refreshed database, for tests that need real commits or a
/// schema of their own. Point `DATABASE_URL` at a throwaway database.
pub fn unrefreshed() -> ApplicationBuilder {
    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("APP_DEBUG", "true"),
        ("APP_URL", "http://nominal.test"),
        ("BCRYPT_ROUNDS", "4"),
        ("BROADCAST_CONNECTION", "discard"),
        ("CACHE_STORE", "memory"),
        ("FEATURE_STORE", "memory"),
        ("INERTIA_SSR", "false"),
        ("INTERFACE_AUTH", "none"),
        ("MAIL_MAILER", "log"),
        ("OTEL_SDK_DISABLED", "true"),
        ("QUEUE_CONNECTION", "sync"),
        ("SENTRY_DSN", ""),
        ("SENTRY_LARAVEL_DSN", ""),
        ("SENTRY_TRACES_SAMPLE_RATE", ""),
        ("SEARCH_ENGINE", "database"),
        ("SESSION_DRIVER", "memory"),
        ("SMS_SENDER", "log"),
        ("WORKFLOW_STORE", "memory"),
    ])
}

/// Creates an empty throwaway database beside the one in `DATABASE_URL` and returns its URL.
/// Falls back to a temporary SQLite file.
pub async fn scratch_database(name: &str) -> String {
    use sqlx::{AssertSqlSafe, Connection};

    let unique = format!("{name}_{}", laravel::str::random(8).to_lowercase());
    let url = std::env::var("DATABASE_URL").unwrap_or_default();

    if url.starts_with("postgres") {
        let mut connection = sqlx::PgConnection::connect(&url)
            .await
            .expect("PostgreSQL is reachable");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {unique}")))
            .execute(&mut connection)
            .await
            .expect("scratch database can be created");

        let mut url = url::Url::parse(&url).expect("DATABASE_URL is a URL");
        url.set_path(&unique);

        return url.to_string();
    }

    if url.starts_with("mysql") {
        let mut connection = sqlx::MySqlConnection::connect(&url).await.expect("MySQL is reachable");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {unique}")))
            .execute(&mut connection)
            .await
            .expect("scratch database can be created");

        let mut url = url::Url::parse(&url).expect("DATABASE_URL is a URL");
        url.set_path(&unique);

        return url.to_string();
    }

    format!(
        "sqlite://{}?mode=rwc&journal_mode=wal",
        std::env::temp_dir().join(format!("{unique}.sqlite")).display()
    )
}

/// Drops a database made by [`scratch_database`].
pub async fn drop_scratch_database(url: &str) {
    use sqlx::{AssertSqlSafe, Connection};

    if let Some(path) = url.strip_prefix("sqlite://") {
        let path = path.split('?').next().unwrap_or_default();
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{path}{suffix}"));
        }

        return;
    }

    let mut parsed = url::Url::parse(url).expect("scratch URL is a URL");
    let name = parsed.path().trim_start_matches('/').to_string();

    if url.starts_with("mysql") {
        parsed.set_path("");
        if let Ok(mut connection) = sqlx::MySqlConnection::connect(parsed.as_str()).await {
            let _ = sqlx::raw_sql(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name}")))
                .execute(&mut connection)
                .await;
        }

        return;
    }

    parsed.set_path("postgres");

    if let Ok(mut connection) = sqlx::PgConnection::connect(parsed.as_str()).await {
        let _ = sqlx::raw_sql(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")))
            .execute(&mut connection)
            .await;
    }
}
