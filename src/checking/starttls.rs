//! The plaintext negotiation some protocols require before a TLS handshake.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::ProbeError;
use super::dialer::BoxedStream;
use crate::enums::StartTls;

const MAX_LINE: usize = 4096;
const MAX_LINES: usize = 100;

/// Asks the server to switch to TLS. Reads byte by byte so nothing after the go-ahead is consumed.
pub(crate) async fn negotiate(stream: &mut BoxedStream, protocol: StartTls) -> Result<(), ProbeError> {
    match protocol {
        StartTls::Auto | StartTls::None => Ok(()),
        StartTls::Postgres => postgres(stream).await,
        StartTls::Smtp => smtp(stream).await,
        StartTls::Imap => imap(stream).await,
        StartTls::Pop3 => pop3(stream).await,
    }
}

async fn postgres(stream: &mut BoxedStream) -> Result<(), ProbeError> {
    const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];

    send(stream, &SSL_REQUEST).await?;

    match stream.read_u8().await? {
        b'S' => Ok(()),
        b'N' => Err(ProbeError::new("PostgreSQL server does not support TLS")),
        _ => Err(ProbeError::new("Unexpected reply to the PostgreSQL TLS request")),
    }
}

async fn smtp(stream: &mut BoxedStream) -> Result<(), ProbeError> {
    smtp_reply(stream, "220").await?;
    send(stream, b"EHLO nominal\r\n").await?;
    smtp_reply(stream, "250").await?;
    send(stream, b"STARTTLS\r\n").await?;
    smtp_reply(stream, "220").await
}

async fn smtp_reply(stream: &mut BoxedStream, expected: &str) -> Result<(), ProbeError> {
    for _ in 0..MAX_LINES {
        let line = read_line(stream).await?;

        if !line.starts_with(expected) {
            return Err(refused("SMTP", &line));
        }
        if line.as_bytes().get(3) != Some(&b'-') {
            return Ok(());
        }
    }

    Err(ProbeError::new("SMTP reply is too long"))
}

async fn imap(stream: &mut BoxedStream) -> Result<(), ProbeError> {
    let greeting = read_line(stream).await?;
    if !greeting.to_ascii_uppercase().starts_with("* OK") {
        return Err(refused("IMAP", &greeting));
    }

    send(stream, b"a1 STARTTLS\r\n").await?;

    for _ in 0..MAX_LINES {
        let line = read_line(stream).await?;

        if line.starts_with('*') {
            continue;
        }
        return if line.to_ascii_uppercase().starts_with("A1 OK") {
            Ok(())
        } else {
            Err(refused("IMAP", &line))
        };
    }

    Err(ProbeError::new("IMAP reply is too long"))
}

async fn pop3(stream: &mut BoxedStream) -> Result<(), ProbeError> {
    let greeting = read_line(stream).await?;
    if !greeting.starts_with("+OK") {
        return Err(refused("POP3", &greeting));
    }

    send(stream, b"STLS\r\n").await?;

    let line = read_line(stream).await?;
    if line.starts_with("+OK") {
        Ok(())
    } else {
        Err(refused("POP3", &line))
    }
}

fn refused(protocol: &str, line: &str) -> ProbeError {
    let line: String = line.chars().filter(|c| !c.is_control()).take(200).collect();

    ProbeError::new(format!("{protocol} STARTTLS failed: {line}"))
}

async fn send(stream: &mut BoxedStream, bytes: &[u8]) -> Result<(), ProbeError> {
    stream.write_all(bytes).await?;
    stream.flush().await?;

    Ok(())
}

async fn read_line(stream: &mut BoxedStream) -> Result<String, ProbeError> {
    let mut line = Vec::new();

    while line.len() < MAX_LINE {
        match stream.read_u8().await? {
            b'\n' => return Ok(String::from_utf8_lossy(&line).trim_end().to_string()),
            byte => line.push(byte),
        }
    }

    Err(ProbeError::new("STARTTLS reply line is too long"))
}
