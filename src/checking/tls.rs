use std::net::IpAddr;
use std::sync::{Arc, LazyLock};

use laravel::time::Timestamp;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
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

static VERIFIED: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };

    let config = ClientConfig::builder_with_provider(PROVIDER.clone())
        .with_safe_default_protocol_versions()
        .expect("ring supports the default TLS versions")
        .with_root_certificates(roots)
        .with_no_client_auth();

    Arc::new(config)
});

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
