use laravel::config::Env;

/// Translates settings from the PHP app's environment into the ones this app reads, so an
/// existing deployment starts without edits. Settings this app already understands win.
pub fn translate(env: &Env) -> Vec<(&'static str, String)> {
    let get = |name: &str| env.get::<String>(name);
    let mut vars = Vec::new();

    if get("DATABASE_URL").is_none()
        && let Some(url) = database_url(env)
    {
        vars.push(("DATABASE_URL", url));
    }

    if get("REDIS_URL").is_none()
        && let Some(url) = redis_url(env)
    {
        vars.push(("REDIS_URL", url));
    }

    if let Some(channels) = get("LOG_CHANNEL") {
        let translated = log_channels(&channels, &get("LOG_STACK").unwrap_or_else(|| "single".into()));
        if translated != channels {
            vars.push(("LOG_CHANNEL", translated));
        }
    }

    // Unique jobs, schedule locks, and metrics need a cache every process shares.
    match get("CACHE_STORE").as_deref() {
        None | Some("file") => vars.push(("CACHE_STORE", "database".into())),
        Some("array") => vars.push(("CACHE_STORE", "memory".into())),
        _ => {}
    }

    match get("SESSION_DRIVER").as_deref() {
        None => vars.push(("SESSION_DRIVER", "database".into())),
        Some("array") => vars.push(("SESSION_DRIVER", "memory".into())),
        _ => {}
    }

    vars
}

fn database_url(env: &Env) -> Option<String> {
    let get = |name: &str| env.get::<String>(name);
    let connection = get("DB_CONNECTION");
    let ssl_mode = get("DB_SSLMODE");

    if let Some(url) = get("DB_URL") {
        let url = match url.split_once("://") {
            Some(("pgsql", rest)) => format!("postgres://{rest}"),
            Some(("mysql2", rest)) => format!("mysql://{rest}"),
            _ => url,
        };

        return Some(match ssl_mode {
            Some(mode) if url.starts_with("postgres") && !url.contains("sslmode=") => {
                with_query(&url, "sslmode", &mode)
            }
            _ => url,
        });
    }

    let (scheme, port) = match connection.as_deref()? {
        "sqlite" => {
            let path = get("DB_DATABASE").unwrap_or_else(|| "database/database.sqlite".into());
            return Some(format!("sqlite://{}", encode(&path, "/:")));
        }
        "pgsql" => ("postgres", "5432"),
        "mysql" => ("mysql", "3306"),
        "mariadb" => ("mariadb", "3306"),
        _ => return None,
    };

    let mut url = format!(
        "{scheme}://{}@{}/{}",
        credentials(
            Some(get("DB_USERNAME").unwrap_or_else(|| "root".into())),
            get("DB_PASSWORD")
        ),
        host_port(
            &get("DB_HOST").unwrap_or_else(|| "127.0.0.1".into()),
            &get("DB_PORT").unwrap_or_else(|| port.into())
        ),
        encode(&get("DB_DATABASE").unwrap_or_else(|| "laravel".into()), ""),
    );

    if scheme == "postgres" {
        if let Some(mode) = ssl_mode {
            url = with_query(&url, "sslmode", &mode);
        }
    } else {
        if let Some(socket) = get("DB_SOCKET") {
            url = with_query(&url, "socket", &socket);
        }
        if let Some(ca) = get("MYSQL_ATTR_SSL_CA") {
            url = with_query(&with_query(&url, "ssl-mode", "verify-ca"), "ssl-ca", &ca);
        }
    }

    Some(url)
}

fn redis_url(env: &Env) -> Option<String> {
    let get = |name: &str| env.get::<String>(name);
    let host = get("REDIS_HOST")?;
    let (scheme, host) = match host.split_once("://") {
        Some(("tls" | "rediss", host)) => ("rediss", host),
        Some((_, host)) => ("redis", host),
        None => ("redis", host.as_str()),
    };
    let credentials = credentials(get("REDIS_USERNAME"), get("REDIS_PASSWORD"));
    let separator = if credentials.is_empty() { "" } else { "@" };
    let address = host_port(host, &get("REDIS_PORT").unwrap_or_else(|| "6379".into()));

    Some(format!("{scheme}://{credentials}{separator}{address}"))
}

fn log_channels(channels: &str, stack: &str) -> String {
    let mut translated: Vec<&str> = Vec::new();

    for channel in channels.split(',').map(str::trim) {
        let members = if channel == "stack" { stack } else { channel };
        for member in members.split(',').map(str::trim) {
            let member = match member {
                "single" | "monthly" => "daily",
                "errorlog" | "syslog" | "slack" | "papertrail" | "stack" => "stderr",
                other => other,
            };
            if !translated.contains(&member) {
                translated.push(member);
            }
        }
    }

    translated.join(",")
}

fn credentials(username: Option<String>, password: Option<String>) -> String {
    let username = encode(&username.unwrap_or_default(), "");

    match password {
        Some(password) => format!("{username}:{}", encode(&password, "")),
        None => username,
    }
}

fn host_port(host: &str, port: &str) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn with_query(url: &str, key: &str, value: &str) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };

    format!("{url}{separator}{key}={}", encode(value, ""))
}

fn encode(value: &str, keep: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ if keep.as_bytes().contains(&byte) => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
