//! Its own test binary, because the trusted roots are fixed once per process.

use std::sync::Arc;
use std::time::Duration;

use app::checking::{SocketOutcome, StreamTlsTransport, TlsTransport, trust_ca_bundle};
use app::enums::{IpFamily, StartTls};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

const CA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-ca.pem");

type Script = &'static [(&'static [u8], &'static [u8])];

fn acceptor() -> TlsAcceptor {
    let certificate = CertificateDer::from_pem_slice(include_bytes!("fixtures/test-server.pem")).unwrap();
    let key = PrivateKeyDer::from_pem_slice(include_bytes!("fixtures/test-server.key")).unwrap();
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .unwrap();

    TlsAcceptor::from(Arc::new(config))
}

/// Plays a script of (expected request, reply) steps in plaintext, then serves TLS.
async fn server(script: Script, upgrade: bool) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    tokio::spawn(async move {
        let (mut socket, _): (TcpStream, _) = listener.accept().await.unwrap();
        for (expected, reply) in script {
            let mut request = vec![0; expected.len()];
            socket.read_exact(&mut request).await.unwrap();
            assert_eq!(&request, expected);
            socket.write_all(reply).await.unwrap();
        }
        if !upgrade {
            return;
        }
        let Ok(mut tls) = acceptor().accept(socket).await else {
            return;
        };
        let mut buffer = [0u8; 16];
        if let Ok(read) = tls.read(&mut buffer).await {
            let _ = tls.write_all(&buffer[..read]).await;
            let _ = tls.flush().await;
        }
    });

    port
}

async fn check(port: u16, starttls: StartTls) -> SocketOutcome {
    StreamTlsTransport::default()
        .connect_with_starttls(
            "127.0.0.1",
            port,
            Duration::from_secs(5),
            IpFamily::Ipv4,
            true,
            Some("ping"),
            None,
            starttls,
        )
        .await
}

#[tokio::test]
async fn trusts_a_configured_ca_and_negotiates_starttls() {
    assert!(trust_ca_bundle("/nonexistent/ca.pem").is_err());
    assert!(trust_ca_bundle(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).is_err());
    trust_ca_bundle(CA).unwrap();

    let scripts: [(StartTls, Script); 5] = [
        (StartTls::None, &[]),
        (StartTls::Postgres, &[(b"\x00\x00\x00\x08\x04\xd2\x16\x2f", b"S")]),
        (
            StartTls::Smtp,
            &[
                (b"", b"220 mail ready\r\n"),
                (b"EHLO nominal\r\n", b"250-mail\r\n250 STARTTLS\r\n"),
                (b"STARTTLS\r\n", b"220 go ahead\r\n"),
            ],
        ),
        (
            StartTls::Imap,
            &[(b"", b"* OK ready\r\n"), (b"a1 STARTTLS\r\n", b"a1 OK begin TLS\r\n")],
        ),
        (
            StartTls::Pop3,
            &[(b"", b"+OK ready\r\n"), (b"STLS\r\n", b"+OK begin\r\n")],
        ),
    ];

    for (protocol, script) in scripts {
        let outcome = check(server(script, true).await, protocol).await;
        assert!(outcome.connected, "{protocol:?}: {:?}", outcome.message);
        assert!(outcome.certificate_expires_at.is_some());
        assert_eq!(outcome.body.as_deref(), Some("ping"));
    }

    let refusals: [(StartTls, Script, &str); 4] = [
        (
            StartTls::Postgres,
            &[(b"\x00\x00\x00\x08\x04\xd2\x16\x2f", b"N")],
            "PostgreSQL server does not support TLS",
        ),
        (
            StartTls::Smtp,
            &[
                (b"", b"220 ready\r\n"),
                (b"EHLO nominal\r\n", b"250 mail\r\n"),
                (b"STARTTLS\r\n", b"454 TLS unavailable\r\n"),
            ],
            "SMTP STARTTLS failed: 454 TLS unavailable",
        ),
        (
            StartTls::Imap,
            &[(b"", b"* OK ready\r\n"), (b"a1 STARTTLS\r\n", b"a1 NO disabled\r\n")],
            "IMAP STARTTLS failed: a1 NO disabled",
        ),
        (
            StartTls::Pop3,
            &[(b"", b"+OK ready\r\n"), (b"STLS\r\n", b"-ERR no\r\n")],
            "POP3 STARTTLS failed: -ERR no",
        ),
    ];

    for (protocol, script, message) in refusals {
        let outcome = check(server(script, false).await, protocol).await;
        assert!(!outcome.connected);
        assert_eq!(outcome.message.as_deref(), Some(message));
    }
}
