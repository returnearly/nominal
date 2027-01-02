use std::collections::HashMap;

use app::config::legacy::translate;
use laravel::config::Env;
use laravel::config::database::{Database, Source};

fn translated(vars: &[(&str, &str)]) -> HashMap<&'static str, String> {
    translate(&Env::from_iter(vars.iter().copied())).into_iter().collect()
}

fn database(vars: &[(&str, &str)]) -> Option<String> {
    translated(vars).remove("DATABASE_URL")
}

#[test]
fn php_database_settings_become_a_url() {
    assert_eq!(
        database(&[
            ("DB_CONNECTION", "pgsql"),
            ("DB_URL", "postgresql://app:secret@db.internal:5432/railway"),
            ("DB_SSLMODE", "disable"),
        ])
        .as_deref(),
        Some("postgresql://app:secret@db.internal:5432/railway?sslmode=disable")
    );
    assert_eq!(
        database(&[
            ("DB_CONNECTION", "mysql"),
            ("DB_HOST", "db"),
            ("DB_DATABASE", "nominal"),
            ("DB_USERNAME", "app"),
            ("DB_PASSWORD", "p@ss/w:rd"),
        ])
        .as_deref(),
        Some("mysql://app:p%40ss%2Fw%3Ard@db:3306/nominal")
    );
    assert_eq!(
        database(&[
            ("DB_CONNECTION", "sqlite"),
            ("DB_DATABASE", "/var/www/html/database/database.sqlite")
        ])
        .as_deref(),
        Some("sqlite:///var/www/html/database/database.sqlite")
    );
    assert_eq!(
        database(&[("DB_CONNECTION", "pgsql"), ("DATABASE_URL", "postgres://db/app")]),
        None
    );
    assert_eq!(database(&[]), None);
}

#[test]
fn a_php_connection_name_works_with_a_url() {
    let app = app::testing::unrefreshed()
        .with_envs([("DB_CONNECTION", "pgsql"), ("DATABASE_URL", "postgres://db/app")])
        .create();
    let config: &Database = &app.config().database;

    assert!(matches!(&config.connections[&config.default].source, Source::Url(url) if url == "postgres://db/app"));
}

#[test]
fn php_redis_logging_and_cache_settings_are_translated() {
    let vars = translated(&[
        ("REDIS_HOST", "redis"),
        ("REDIS_PASSWORD", "secret"),
        ("LOG_CHANNEL", "stack"),
        ("LOG_STACK", "single,stderr"),
        ("CACHE_STORE", "array"),
    ]);

    assert_eq!(vars["REDIS_URL"], "redis://:secret@redis:6379");
    assert_eq!(vars["LOG_CHANNEL"], "daily,stderr");
    assert_eq!(vars["CACHE_STORE"], "memory");
    assert_eq!(vars["SESSION_DRIVER"], "database");

    assert_eq!(
        translated(&[("REDIS_HOST", "redis"), ("REDIS_PASSWORD", "null")])["REDIS_URL"],
        "redis://redis:6379"
    );
    assert_eq!(translated(&[("LOG_CHANNEL", "stack")])["LOG_CHANNEL"], "daily");
}

#[test]
fn current_settings_are_left_alone() {
    let vars = translated(&[
        ("DATABASE_URL", "postgres://db/app"),
        ("REDIS_URL", "redis://cache:6379"),
        ("REDIS_HOST", "other"),
        ("LOG_CHANNEL", "stderr"),
        ("CACHE_STORE", "redis"),
        ("SESSION_DRIVER", "database"),
    ]);

    assert!(vars.is_empty());
}
