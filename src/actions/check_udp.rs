use std::sync::Arc;

use super::EvaluateCheckConditions;
use crate::checking::{ProbeResult, SocketAddress, SocketOutcome, UdpTransport};
use crate::enums::BodyEncoding;
use crate::models::Monitor;

#[derive(Clone)]
pub struct CheckUdp {
    conditions: EvaluateCheckConditions,
    transport: Arc<dyn UdpTransport>,
}

impl CheckUdp {
    pub fn new(conditions: EvaluateCheckConditions, transport: Arc<dyn UdpTransport>) -> Self {
        Self { conditions, transport }
    }

    pub async fn handle(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        let outcome = match SocketAddress::parse(&monitor.target, None) {
            Ok(address) => match payload(monitor, address.port) {
                Ok((body, encoding)) => {
                    self.transport
                        .connect(
                            &address.host,
                            address.port,
                            super::timeout(monitor),
                            monitor.ip_family,
                            body.as_deref(),
                            encoding,
                        )
                        .await
                }
                Err(error) => SocketOutcome::failed(None, error, None),
            },
            Err(error) => SocketOutcome::failed(None, error.to_string(), None),
        };

        let context = super::socket_context(&outcome);

        super::socket_result(&self.conditions, monitor, expressions, outcome, context).await
    }
}

const NTP_PORT: u16 = 123;

/// An NTPv3 client request: version 3, mode 3, then 47 zero bytes.
const NTP_REQUEST: [u8; 48] = {
    let mut request = [0; 48];
    request[0] = 0x1b;
    request
};

/// The datagram to send. Without one, a monitor on the NTP port sends an NTP request.
fn payload(monitor: &Monitor, port: u16) -> Result<(Option<Vec<u8>>, BodyEncoding), &'static str> {
    match monitor.request_body.as_deref().filter(|body| !body.is_empty()) {
        Some(body) => {
            let encoding = monitor.request_body_encoding;
            Ok((Some(encoding.decode(body)?), encoding))
        }
        None if port == NTP_PORT => Ok((Some(NTP_REQUEST.to_vec()), BodyEncoding::Hex)),
        None => Ok((None, BodyEncoding::Text)),
    }
}
