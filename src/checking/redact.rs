use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::url_parts::raw_url_decode;

const MASK: &str = "***";

static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s"'<>]+"#).expect("valid regex"));

const SECRET_PARTS: [&str; 12] = [
    "password",
    "passwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "api-key",
    "access_key",
    "accesskey",
    "private_key",
    "signature",
    "credential",
];
const SECRET_NAMES: [&str; 9] = [
    "key",
    "auth",
    "authorization",
    "pass",
    "pwd",
    "sig",
    "jwt",
    "session",
    "sessionid",
];

fn is_secret(name: &str) -> bool {
    let name = raw_url_decode(name).to_lowercase();

    SECRET_NAMES.contains(&name.as_str()) || SECRET_PARTS.iter().any(|part| name.contains(part))
}

/// Masks passwords and secret query parameters in every URL inside `text`.
pub fn redact_credentials(text: &str) -> String {
    URL.replace_all(text, |captures: &Captures<'_>| redact_url(&captures[0]))
        .into_owned()
}

/// Masks everything before the last `@` of a target that doesn't parse, where an unescaped
/// password may hold `/`, `?`, or `#`.
pub fn redact_unparsed(target: &str) -> String {
    let start = target.find("://").map_or(0, |index| index + 3);

    match target[start..].rfind('@') {
        Some(at) => format!("{}{MASK}{}", &target[..start], redact_query(&target[start + at..])),
        None => redact_query(target),
    }
}

fn redact_url(url: &str) -> String {
    let Some(index) = url.find("://") else {
        return url.to_string();
    };
    let (scheme, rest) = url.split_at(index + 3);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);

    let authority = match authority.rfind('@') {
        Some(at) => {
            let host = &authority[at..];
            match authority[..at].split_once(':') {
                Some((user, _)) => format!("{user}:{MASK}{host}"),
                None if is_database(scheme) => authority.to_string(),
                None => format!("{MASK}{host}"),
            }
        }
        None => authority.to_string(),
    };

    format!("{scheme}{authority}{}", redact_query(tail))
}

fn is_database(scheme: &str) -> bool {
    let scheme = scheme.trim_end_matches("://").to_lowercase();

    ["mysql", "mariadb", "redis", "postgres", "pgsql"]
        .iter()
        .any(|prefix| scheme.starts_with(prefix))
}

fn redact_query(tail: &str) -> String {
    let Some((path, query)) = tail.split_once('?') else {
        return tail.to_string();
    };
    let (query, fragment) = match query.split_once('#') {
        Some((query, fragment)) => (query, format!("#{fragment}")),
        None => (query, String::new()),
    };

    let pairs: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) if !value.is_empty() && is_secret(name) => {
                // Keep punctuation that closes the URL inside a sentence.
                let kept = value.trim_end_matches([')', ']', ',', '.']);
                format!("{name}={MASK}{}", &value[kept.len()..])
            }
            _ => pair.to_string(),
        })
        .collect();

    format!("{path}?{}{fragment}", pairs.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_credentials_in_urls() {
        for (input, expected) in [
            ("https://example.com/health?full=1", "https://example.com/health?full=1"),
            ("https://me:hunter2@example.com/", "https://me:***@example.com/"),
            ("https://ghp_abc@example.com/", "https://***@example.com/"),
            ("postgres://app@db:5432/app", "postgres://app@db:5432/app"),
            (
                "postgres://app:***@db:5432/app?password=x&sslmode=require",
                "postgres://app:***@db:5432/app?password=***&sslmode=require",
            ),
            (
                "https://example.com/?a=1&api_key=abc#top",
                "https://example.com/?a=1&api_key=***#top",
            ),
            (
                "error sending request for url (https://example.com/?access_token=abc)",
                "error sending request for url (https://example.com/?access_token=***)",
            ),
            ("backup-job", "backup-job"),
        ] {
            assert_eq!(redact_credentials(input), expected);
        }

        assert_eq!(redact_unparsed("postgres://me:p/ss@db/app"), "postgres://***@db/app");
    }
}
