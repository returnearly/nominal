use app::checking::DatabaseUrl;
use app::enums::MonitorType;

type Case = (
    &'static str,
    MonitorType,
    &'static str,
    u16,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

#[test]
fn parses_mysql_redis_and_postgres_connection_urls() {
    let cases: [Case; 9] = [
        (
            "mysql://app:secret@db.example.com:3306/app",
            MonitorType::Mysql,
            "db.example.com",
            3306,
            Some("app"),
            Some("secret"),
            Some("app"),
        ),
        (
            "mysql://app@127.0.0.1/mysql",
            MonitorType::Mysql,
            "127.0.0.1",
            3306,
            Some("app"),
            None,
            Some("mysql"),
        ),
        (
            "mariadb://root@localhost:3307/",
            MonitorType::Mysql,
            "localhost",
            3307,
            Some("root"),
            None,
            None,
        ),
        (
            "redis://:cachepass@cache.example.com:6379/0",
            MonitorType::Redis,
            "cache.example.com",
            6379,
            None,
            Some("cachepass"),
            Some("0"),
        ),
        (
            "rediss://default:acl@cache.example.com/1",
            MonitorType::Redis,
            "cache.example.com",
            6380,
            Some("default"),
            Some("acl"),
            Some("1"),
        ),
        (
            "postgres://app:secret@db.example.com:5432/app",
            MonitorType::Postgres,
            "db.example.com",
            5432,
            Some("app"),
            Some("secret"),
            Some("app"),
        ),
        (
            "postgresql://app@db.example.com/app",
            MonitorType::Postgres,
            "db.example.com",
            5432,
            Some("app"),
            None,
            Some("app"),
        ),
        (
            "postgres://app:p%40ss@db.example.com/app",
            MonitorType::Postgres,
            "db.example.com",
            5432,
            Some("app"),
            Some("p@ss"),
            Some("app"),
        ),
        (
            "mysql://app:secret@[2001:db8::1]:3306/app",
            MonitorType::Mysql,
            "2001:db8::1",
            3306,
            Some("app"),
            Some("secret"),
            Some("app"),
        ),
    ];

    for (target, monitor_type, host, port, user, password, database) in cases {
        let url = DatabaseUrl::parse(target, monitor_type).unwrap_or_else(|error| panic!("{target}: {error}"));

        assert_eq!(url.host, host, "{target}");
        assert_eq!(url.port, port, "{target}");
        assert_eq!(url.user.as_deref(), user, "{target}");
        assert_eq!(url.password.as_deref(), password, "{target}");
        assert_eq!(url.database.as_deref(), database, "{target}");
    }
}

#[test]
fn enables_tls_from_the_scheme_or_sslmode_query() {
    let parse = |target: &str, monitor_type| DatabaseUrl::parse(target, monitor_type).unwrap();

    assert!(parse("rediss://cache.example.com", MonitorType::Redis).uses_tls());
    assert!(parse("mysqls://db.example.com", MonitorType::Mysql).uses_tls());
    assert!(parse("postgres://db.example.com/app?sslmode=require", MonitorType::Postgres).uses_tls());
    assert!(!parse("postgres://db.example.com/app", MonitorType::Postgres).uses_tls());
    assert_eq!(
        parse("postgres://db.example.com/app?sslmode=require", MonitorType::Postgres).ssl_mode(true),
        "require"
    );
    assert_eq!(
        parse("postgresqls://db.example.com/app", MonitorType::Postgres).ssl_mode(true),
        "verify-full"
    );
    assert_eq!(
        parse("postgresqls://db.example.com/app", MonitorType::Postgres).ssl_mode(false),
        "require"
    );
}

#[test]
fn exposes_query_options() {
    let url = DatabaseUrl::parse(
        "mysql://db.example.com/app?charset=utf8mb4&ssl=true",
        MonitorType::Mysql,
    )
    .unwrap();

    assert_eq!(url.option("charset"), Some("utf8mb4"));
    assert_eq!(url.option("missing"), None);
}

#[test]
fn redacts_passwords_in_connection_urls() {
    let url = DatabaseUrl::parse(
        "mysql://app:super-secret@db.example.com:3306/app?charset=utf8mb4",
        MonitorType::Mysql,
    )
    .unwrap();

    assert_eq!(
        url.redacted(),
        "mysql://app:***@db.example.com:3306/app?charset=utf8mb4"
    );
    assert_eq!(
        DatabaseUrl::parse("redis://:secret@cache.example.com:6379/0", MonitorType::Redis)
            .unwrap()
            .redacted(),
        "redis://:***@cache.example.com:6379/0"
    );
}

#[test]
fn rejects_urls_that_do_not_match_the_monitor_type() {
    assert!(DatabaseUrl::parse("redis://cache.example.com", MonitorType::Mysql).is_err());
    assert!(DatabaseUrl::parse("db.example.com:3306", MonitorType::Mysql).is_err());
    assert!(DatabaseUrl::parse("https://example.com", MonitorType::Http).is_err());
}
