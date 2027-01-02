use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, LazyLock, OnceLock};

use laravel::time::Timestamp;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use tokio_rustls::TlsConnector;

use super::dialer::BoxedStream;
use super::url_parts::unbracket;
use super::{ProbeError, io_message};

/// How to wrap a dialed connection in TLS, mirroring PHP's `verify_peer` / `peer_name` stream options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlsOptions {
    pub verify: bool,
    pub server_name: String,
}

impl TlsOptions {
    pub fn new(server_name: impl Into<String>, verify: bool) -> Self {
        Self {
            verify,
            server_name: server_name.into(),
        }
    }
}

static PROVIDER: LazyLock<Arc<CryptoProvider>> = LazyLock::new(|| Arc::new(rustls::crypto::ring::default_provider()));

static BUNDLE: OnceLock<Vec<CertificateDer<'static>>> = OnceLock::new();

/// Trusts the certificate authorities in a PEM bundle alongside the system and public roots.
/// Call once at startup, before any check runs.
pub fn trust_ca_bundle(path: &str) -> Result<(), ProbeError> {
    let invalid = |reason: String| ProbeError::new(format!("NOMINAL_CA_BUNDLE [{path}]: {reason}"));
    let pem = std::fs::read(Path::new(path)).map_err(|error| invalid(io_message(&error)))?;
    let certificates = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| invalid(error.to_string()))?;

    if certificates.is_empty() {
        return Err(invalid("no certificates found".into()));
    }

    let mut store = RootCertStore::empty();
    for certificate in &certificates {
        store
            .add(certificate.clone())
            .map_err(|error| invalid(error.to_string()))?;
    }

    let _ = BUNDLE.set(certificates);

    Ok(())
}

/// Usable roots from the system trust store and the configured bundle.
static EXTRA_ROOTS: LazyLock<Vec<CertificateDer<'static>>> = LazyLock::new(|| {
    let mut store = RootCertStore::empty();

    rustls_native_certs::load_native_certs()
        .certs
        .into_iter()
        .chain(BUNDLE.get().into_iter().flatten().cloned())
        .filter(|certificate| store.add(certificate.clone()).is_ok())
        .collect()
});

static VERIFIED: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let mut roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    roots.add_parsable_certificates(EXTRA_ROOTS.iter().cloned());

    let config = ClientConfig::builder_with_provider(PROVIDER.clone())
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();

    Arc::new(config)
});

pub(crate) fn extra_roots_pem() -> Vec<u8> {
    use base64::Engine;

    static PEM: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let mut pem = String::new();
        for certificate in EXTRA_ROOTS.iter() {
            let encoded = base64::engine::general_purpose::STANDARD.encode(certificate.as_ref());
            pem.push_str("-----BEGIN CERTIFICATE-----\n");
            for line in encoded.as_bytes().chunks(64) {
                pem.push_str(&String::from_utf8_lossy(line));
                pem.push('\n');
            }
            pem.push_str("-----END CERTIFICATE-----\n");
        }
        pem.into_bytes()
    });

    PEM.clone()
}

static UNVERIFIED: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let verifier = AcceptAnyCertificate {
        algorithms: PROVIDER.signature_verification_algorithms,
    };

    let config = ClientConfig::builder_with_provider(PROVIDER.clone())
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS versions")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();

    Arc::new(config)
});

pub(crate) fn client_config(verify: bool) -> Arc<ClientConfig> {
    if verify { VERIFIED.clone() } else { UNVERIFIED.clone() }
}

/// Run a TLS client handshake over the stream, returning the encrypted stream and the peer's certificate chain.
pub(crate) async fn handshake(
    stream: BoxedStream,
    options: &TlsOptions,
) -> Result<(BoxedStream, Vec<CertificateDer<'static>>), ProbeError> {
    let host = unbracket(&options.server_name);
    let server_name = match host.parse::<IpAddr>() {
        Ok(ip) => ServerName::IpAddress(ip.into()),
        Err(_) => ServerName::try_from(host.to_string())
            .map_err(|_| ProbeError::new(format!("Invalid TLS server name [{host}].")))?,
    };

    let connector = TlsConnector::from(client_config(options.verify));
    let tls = connector
        .connect(server_name, stream)
        .await
        .map_err(|error| ProbeError::new(io_message(&error)))?;

    let certificates = tls
        .get_ref()
        .1
        .peer_certificates()
        .map(|chain| chain.iter().map(|cert| cert.clone().into_owned()).collect())
        .unwrap_or_default();

    Ok((Box::new(tls), certificates))
}

/// The `notAfter` of the leaf certificate in a peer chain.
pub fn certificate_expiry(chain: &[CertificateDer<'_>]) -> Option<Timestamp> {
    let (_, certificate) = x509_parser::parse_x509_certificate(chain.first()?.as_ref()).ok()?;

    Timestamp::from_second(certificate.validity().not_after.timestamp()).ok()
}

#[derive(Debug)]
struct AcceptAnyCertificate {
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}
