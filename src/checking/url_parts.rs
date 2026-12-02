//! A port of the subset of PHP's `parse_url()` the checks rely on, so targets parse identically...

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UrlParts {
    pub scheme: Option<String>,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub host: Option<String>,
    pub port: Option<u32>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// Whether the target starts with a `scheme://` prefix (`#^[a-z][a-z0-9+.-]*://#i`).
pub(crate) fn has_scheme(target: &str) -> bool {
    scheme_length(target).is_some()
}

fn scheme_length(target: &str) -> Option<usize> {
    let bytes = target.as_bytes();

    if !bytes.first()?.is_ascii_alphabetic() {
        return None;
    }

    let length = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
        .count();

    target[length..].starts_with("://").then_some(length)
}

/// Parse a `scheme://user:pass@host:port/path?query#fragment` URL, or `None` where PHP returns `false`.
pub(crate) fn parse_url(target: &str) -> Option<UrlParts> {
    let mut parts = UrlParts::default();
    let scheme_length = scheme_length(target)?;
    parts.scheme = Some(target[..scheme_length].to_string());

    let rest = &target[scheme_length + 3..];
    let (rest, fragment) = split_off(rest, '#');
    parts.fragment = fragment;

    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    let (path, query) = split_off(tail, '?');
    parts.path = (!path.is_empty()).then(|| path.to_string());
    parts.query = query;

    let host_port = match authority.rfind('@') {
        Some(at) => {
            let userinfo = &authority[..at];

            match userinfo.split_once(':') {
                Some((user, pass)) => {
                    parts.user = Some(user.to_string());
                    parts.pass = Some(pass.to_string());
                }
                None => parts.user = Some(userinfo.to_string()),
            }

            &authority[at + 1..]
        }
        None => authority,
    };

    let (host, port) = if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        let after = &host_port[end + 1..];

        match after.strip_prefix(':') {
            Some(port) => (&host_port[..=end], Some(port)),
            None if after.is_empty() => (&host_port[..=end], None),
            None => return None,
        }
    } else {
        match host_port.rfind(':') {
            Some(colon) => (&host_port[..colon], Some(&host_port[colon + 1..])),
            None => (host_port, None),
        }
    };

    if let Some(port) = port.filter(|port| !port.is_empty()) {
        if !port.bytes().all(|byte| byte.is_ascii_digit()) || port.len() > 5 {
            return None;
        }

        let port: u32 = port.parse().ok()?;

        if port > 65535 {
            return None;
        }

        parts.port = Some(port);
    }

    parts.host = (!host.is_empty()).then(|| host.to_string());

    Some(parts)
}

fn split_off(value: &str, separator: char) -> (&str, Option<String>) {
    match value.split_once(separator) {
        Some((before, after)) => (before, Some(after.to_string())),
        None => (value, None),
    }
}

/// PHP's `rawurldecode()`: `%XX` escapes only, leaving `+` alone.
pub(crate) fn raw_url_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                decoded.push(high << 4 | low);
                i += 3;
                continue;
            }
        }

        decoded.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|digit| digit as u8)
}

/// Strip the brackets PHP's `parse_url()` leaves around IPv6 hosts.
pub(crate) fn unbracket(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host)
}

pub(crate) fn is_ipv6(host: &str) -> bool {
    host.parse::<std::net::Ipv6Addr>().is_ok()
}

pub(crate) fn is_ip(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_ok()
}
