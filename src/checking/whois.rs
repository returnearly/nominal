use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use laravel::cache;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::ProbeError;
use super::dialer::connect_tcp;
use crate::enums::IpFamily;

const IANA_SERVER: &str = "whois.iana.org";

const TLDS_WITHOUT_EXPIRATION: [&str; 8] = ["at", "be", "ch", "co.at", "de", "eu", "nl", "or.at"];

const SEEDED_REFERRALS: [(&str, &str); 9] = [
    ("com", "whois.verisign-grs.com"),
    ("io", "whois.nic.io"),
    ("net", "whois.verisign-grs.com"),
    ("org", "whois.publicinterestregistry.org"),
    ("sh", "whois.nic.sh"),
    ("uk", "whois.nic.uk"),
    ("mx", "whois.mx"),
    ("ro", "whois.rotld.ro"),
    ("kr", "whois.krnic.net"),
];

const DATE_FORMATS: [&str; 12] = [
    "Y-m-d\\TH:i:sP",
    "Y-m-d\\TH:i:s.vP",
    "Y-m-d H:i:s",
    "Y-m-d H:i:s T",
    "Y-m-d",
    "d-M-Y H:i:s T",
    "d-M-Y",
    "d.m.Y",
    "d/m/Y H:i:s",
    "Y. m. d.",
    "Y.m.d",
    "Ymd",
];

const REFERRAL_TTL: Duration = Duration::from_secs(30 * 86400);

#[async_trait]
pub trait WhoisTransport: Send + Sync {
    async fn query(&self, server: &str, query: &str, timeout: Duration) -> Result<String, ProbeError>;
}

/// Queries a WHOIS server over TCP port 43.
#[derive(Clone, Copy, Debug, Default)]
pub struct TcpWhoisTransport;

#[async_trait]
impl WhoisTransport for TcpWhoisTransport {
    async fn query(&self, server: &str, query: &str, timeout: Duration) -> Result<String, ProbeError> {
        let address = if server.contains(':') {
            server.to_string()
        } else {
            format!("{server}:43")
        };
        let failed = |error: ProbeError| ProbeError::new(format!("WHOIS query to {address} failed: {error}"));
        let (host, port) = address.rsplit_once(':').unwrap_or((&address, "43"));
        let port = port.parse().unwrap_or(43);

        let mut stream = tokio::time::timeout(timeout, connect_tcp(host, port, IpFamily::Any))
            .await
            .map_err(|_| failed(ProbeError::new("Connection timed out")))?
            .map_err(failed)?;

        stream
            .write_all(format!("{query}\r\n").as_bytes())
            .await
            .map_err(|error| failed(error.into()))?;

        let mut output = Vec::new();
        let _ = tokio::time::timeout(timeout, stream.read_to_end(&mut output)).await;

        if output.is_empty() {
            return Err(ProbeError::new(format!("WHOIS query to {address} returned an empty response.")));
        }

        Ok(String::from_utf8_lossy(&output).into_owned())
    }
}

/// Finds a domain's registry WHOIS server and reads its expiration date from the response.
#[derive(Clone)]
pub struct WhoisClient {
    transport: Arc<dyn WhoisTransport>,
}

impl Default for WhoisClient {
    fn default() -> Self {
        Self::new(Arc::new(TcpWhoisTransport))
    }
}

impl WhoisClient {
    pub fn new(transport: Arc<dyn WhoisTransport>) -> Self {
        Self { transport }
    }

    pub async fn expiration_date(&self, hostname: &str, timeout: Duration) -> Option<DateTime<FixedOffset>> {
        let text = self.query(hostname, timeout).await?;

        self.parse(hostname, &text)
    }

    pub async fn query(&self, hostname: &str, timeout: Duration) -> Option<String> {
        let tld = tld(hostname)?;

        if tld_omits_expiration(&tld, hostname) {
            return None;
        }

        if tld == "ua" {
            let server = format!("whois.{}", ua_tld(hostname));

            return self.transport.query(&server, hostname, timeout).await.ok();
        }

        if let Some(referral) = referral(&tld).await {
            return self.transport.query(&referral, hostname, timeout).await.ok();
        }

        let iana = self.transport.query(IANA_SERVER, &tld, timeout).await.ok()?;

        let Some(server) = referral_from_iana(&iana) else {
            return Some(iana);
        };

        let _ = cache::put(&referral_key(&tld), &server, REFERRAL_TTL).await;

        self.transport.query(&server, hostname, timeout).await.ok()
    }

    /// The last parseable expiration date in a WHOIS response.
    pub fn parse(&self, hostname: &str, text: &str) -> Option<DateTime<FixedOffset>> {
        let mut expiration = None;

        for line in text.split("\r\n").flat_map(|line| line.split(['\n', '\r'])) {
            let Some((key, value)) = line.trim().split_once(':') else {
                continue;
            };

            let key = key.trim().to_lowercase();
            let value = value.trim();

            if value.is_empty() {
                continue;
            }

            if key.contains("expir") || (key == "paid-till" && suffix_is(hostname, &["ru", "su"])) {
                expiration = parse_date(hostname, value).or(expiration);
            }
        }

        expiration
    }
}

fn parse_date(hostname: &str, value: &str) -> Option<DateTime<FixedOffset>> {
    let formats: &[&str] = match hostname {
        h if h.ends_with(".pp.ua") => &["d-M-Y H:i:s T"],
        h if h.ends_with(".ua") => &["Y-m-d H:i:sP", "Y-m-d H:i:s"],
        h if h.ends_with(".uk") => &["d-M-Y"],
        h if h.ends_with(".cz") => &["d.m.Y"],
        h if h.ends_with(".im") => &["d/m/Y H:i:s"],
        h if h.ends_with(".br") => &["Ymd"],
        h if h.ends_with(".cn") => &["Y-m-d H:i:s"],
        h if h.ends_with(".kr") => &["Y. m. d."],
        h if suffix_is(h, &["mx", "lt", "ro"]) => &["Y-m-d"],
        _ => &DATE_FORMATS,
    };

    formats
        .iter()
        .find_map(|format| {
            create_from_format(format, value).or_else(|| create_from_format(format, &value.to_uppercase()))
        })
        .or_else(|| parse_free_form(value))
}

/// A port of PHP's `DateTimeImmutable::createFromFormat('!'.$format, $value)` for the specifiers WHOIS needs.
pub(crate) fn create_from_format(format: &str, value: &str) -> Option<DateTime<FixedOffset>> {
    let (mut year, mut month, mut day) = (1970, 1, 1);
    let (mut hour, mut minute, mut second, mut millis) = (0, 0, 0, 0);
    let mut offset = 0;
    let mut rest = value;
    let mut specifiers = format.chars();

    while let Some(specifier) = specifiers.next() {
        match specifier {
            'Y' => year = take_digits(&mut rest, 4, 4)? as i32,
            'm' => month = take_digits(&mut rest, 1, 2)?,
            'd' => day = take_digits(&mut rest, 1, 2)?,
            'H' => hour = take_digits(&mut rest, 1, 2)?,
            'i' => minute = take_digits(&mut rest, 2, 2)?,
            's' => second = take_digits(&mut rest, 2, 2)?,
            'v' => millis = take_digits(&mut rest, 3, 3)?,
            'M' => month = take_month(&mut rest)?,
            'P' | 'T' | 'O' | 'e' => offset = take_timezone(&mut rest)?,
            '\\' => rest = rest.strip_prefix(specifiers.next()?)?,
            literal => rest = rest.strip_prefix(literal)?,
        }
    }

    if !rest.is_empty() {
        return None;
    }

    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let time = NaiveTime::from_hms_milli_opt(hour, minute, second, millis)?;

    FixedOffset::east_opt(offset)?
        .from_local_datetime(&NaiveDateTime::new(date, time))
        .single()
}

fn take_digits(rest: &mut &str, min: usize, max: usize) -> Option<u32> {
    let count = rest.bytes().take(max).take_while(u8::is_ascii_digit).count();

    if count < min {
        return None;
    }

    let (digits, remaining) = rest.split_at(count);
    *rest = remaining;

    digits.parse().ok()
}

fn take_month(rest: &mut &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];

    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let word = rest[..letters].to_ascii_lowercase();
    let month = MONTHS
        .iter()
        .position(|name| word.len() >= 3 && (name.starts_with(&word) || *name == word))?;
    *rest = &rest[letters..];

    Some(month as u32 + 1)
}

/// Accepts the timezone forms PHP's `T`/`P`/`O`/`e` all parse: `Z`, `UTC`/`GMT`, and `±HH[:MM]` offsets.
fn take_timezone(rest: &mut &str) -> Option<i32> {
    for (name, offset) in [("UTC", 0), ("GMT", 0), ("Z", 0)] {
        if rest.len() >= name.len() && rest[..name.len()].eq_ignore_ascii_case(name) {
            *rest = &rest[name.len()..];

            return Some(offset);
        }
    }

    let sign = match rest.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    *rest = &rest[1..];

    let hours = take_digits(rest, 2, 2)? as i32;
    *rest = rest.strip_prefix(':').unwrap_or(rest);
    let minutes = take_digits(rest, 2, 2).unwrap_or(0) as i32;

    Some(sign * (hours * 3600 + minutes * 60))
}

/// A modest stand-in for PHP's free-form `new DateTimeImmutable($value)` parser.
pub(crate) fn parse_free_form(value: &str) -> Option<DateTime<FixedOffset>> {
    let utc = FixedOffset::east_opt(0)?;

    DateTime::parse_from_rfc3339(value)
        .or_else(|_| DateTime::parse_from_rfc2822(value))
        .ok()
        .or_else(|| {
            ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f", "%Y/%m/%d %H:%M:%S"]
                .iter()
                .find_map(|format| NaiveDateTime::parse_from_str(value, format).ok())
                .or_else(|| {
                    ["%Y/%m/%d", "%d %B %Y", "%B %d %Y", "%d-%b-%Y"]
                        .iter()
                        .find_map(|format| NaiveDate::parse_from_str(value, format).ok())
                        .and_then(|date| date.and_hms_opt(0, 0, 0))
                })
                .and_then(|naive| utc.from_local_datetime(&naive).single())
        })
}

async fn referral(tld: &str) -> Option<String> {
    if let Ok(Some(cached)) = cache::get::<String>(&referral_key(tld)).await {
        if !cached.is_empty() {
            return Some(cached);
        }
    }

    SEEDED_REFERRALS
        .iter()
        .find(|(seeded, _)| *seeded == tld)
        .map(|(_, server)| server.to_string())
}

fn referral_key(tld: &str) -> String {
    format!("nominal:whois:referral:{tld}")
}

fn referral_from_iana(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.get(..6).filter(|prefix| prefix.eq_ignore_ascii_case("whois:"))?;

        line[6..].split_whitespace().next().map(String::from)
    })
}

fn tld(hostname: &str) -> Option<String> {
    let (_, tld) = hostname.rsplit_once('.')?;

    Some(tld.to_lowercase())
}

fn ua_tld(hostname: &str) -> String {
    let parts: Vec<&str> = hostname.split('.').collect();

    match parts.as_slice() {
        [.., second, last] if parts.len() > 2 && second.len() < 4 => format!("{second}.{last}"),
        _ => "ua".into(),
    }
}

fn tld_omits_expiration(tld: &str, hostname: &str) -> bool {
    TLDS_WITHOUT_EXPIRATION
        .iter()
        .any(|blocked| tld == *blocked || hostname.ends_with(&format!(".{blocked}")))
}

fn suffix_is(hostname: &str, suffixes: &[&str]) -> bool {
    suffixes.iter().any(|suffix| hostname.ends_with(&format!(".{suffix}")))
}
