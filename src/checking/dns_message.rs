use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::ProbeError;
use crate::enums::DnsQueryType;

const RCODES: [&str; 11] = [
    "NOERROR", "FORMERR", "SERVFAIL", "NXDOMAIN", "NOTIMP", "REFUSED", "YXDOMAIN", "YXRRSET", "NXRRSET", "NOTAUTH",
    "NOTZONE",
];

/// A parsed DNS response: its response code and the decoded answer records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsResponse {
    pub rcode: String,
    pub answers: Vec<String>,
}

/// Encodes DNS queries and decodes responses on the wire (RFC 1035).
pub struct DnsMessage;

impl DnsMessage {
    pub fn query(name: &str, query_type: DnsQueryType, id: u16) -> Result<Vec<u8>, ProbeError> {
        let mut packet = Vec::with_capacity(32);

        for field in [id, 0x0100, 1, 0, 0, 0] {
            packet.extend(field.to_be_bytes());
        }

        packet.extend(encode_name(&Self::query_name(name, query_type)?));
        packet.extend(query_type.wire_type().to_be_bytes());
        packet.extend(1u16.to_be_bytes());

        Ok(packet)
    }

    pub fn parse(packet: &[u8]) -> Result<DnsResponse, ProbeError> {
        if packet.len() < 12 {
            return Err(ProbeError::new("DNS response is too short."));
        }

        let flags = read_u16(packet, 2);
        let question_count = read_u16(packet, 4);
        let answer_count = read_u16(packet, 6);
        let code = usize::from(flags & 0x000F);
        let rcode = RCODES
            .get(code)
            .map_or_else(|| code.to_string(), |rcode| rcode.to_string());
        let mut offset = 12;

        for _ in 0..question_count {
            read_name(packet, &mut offset, 0)?;
            offset += 4;
        }

        let mut answers = Vec::new();

        for _ in 0..answer_count {
            read_name(packet, &mut offset, 0)?;

            if packet.len() < offset + 10 {
                break;
            }

            let record_type = read_u16(packet, offset);
            let length = usize::from(read_u16(packet, offset + 8));
            offset += 10;

            if packet.len() < offset + length {
                break;
            }

            let rdata_offset = offset;
            offset += length;

            if let Some(decoded) = decode_rdata(packet, &packet[rdata_offset..offset], record_type, rdata_offset)? {
                answers.push(decoded);
            }
        }

        Ok(DnsResponse { rcode, answers })
    }

    /// The name to put in the question, reversing IPs into `in-addr.arpa` / `ip6.arpa` names for PTR queries.
    pub fn query_name(name: &str, query_type: DnsQueryType) -> Result<String, ProbeError> {
        let name = name.trim();

        if name.is_empty() {
            return Err(ProbeError::new("DNS query name cannot be empty."));
        }

        if query_type != DnsQueryType::Ptr {
            return Ok(name.trim_end_matches('.').to_string());
        }

        Ok(match name.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) => {
                let octets: Vec<String> = ip.octets().iter().rev().map(u8::to_string).collect();

                format!("{}.in-addr.arpa", octets.join("."))
            }
            Ok(IpAddr::V6(ip)) => {
                let nibbles: Vec<String> = ip
                    .octets()
                    .iter()
                    .flat_map(|byte| [byte >> 4, byte & 0x0F])
                    .rev()
                    .map(|nibble| format!("{nibble:x}"))
                    .collect();

                format!("{}.ip6.arpa", nibbles.join("."))
            }
            Err(_) => name.trim_end_matches('.').to_string(),
        })
    }
}

fn read_u16(packet: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([packet[offset], packet[offset + 1]])
}

fn encode_name(name: &str) -> Vec<u8> {
    let mut encoded = Vec::new();
    let name = name.trim_end_matches('.');

    if !name.is_empty() {
        for label in name.split('.') {
            encoded.push(label.len() as u8);
            encoded.extend(label.as_bytes());
        }
    }

    encoded.push(0);

    encoded
}

fn read_name(packet: &[u8], offset: &mut usize, depth: u8) -> Result<String, ProbeError> {
    if depth > 10 || *offset >= packet.len() {
        return Err(ProbeError::new("Invalid DNS name."));
    }

    let mut labels: Vec<String> = Vec::new();

    while *offset < packet.len() {
        let length = packet[*offset];

        if length == 0 {
            *offset += 1;
            break;
        }

        if length & 0xC0 == 0xC0 {
            if *offset + 1 >= packet.len() {
                return Err(ProbeError::new("Invalid DNS compression pointer."));
            }

            let mut jump = (usize::from(length & 0x3F) << 8) | usize::from(packet[*offset + 1]);
            *offset += 2;
            labels.push(read_name(packet, &mut jump, depth + 1)?);
            labels.retain(|label| !label.is_empty());

            return Ok(labels.join("."));
        }

        *offset += 1;
        let end = (*offset + usize::from(length)).min(packet.len());
        labels.push(String::from_utf8_lossy(&packet[*offset..end]).into_owned());
        *offset += usize::from(length);
    }

    Ok(labels.join("."))
}

fn decode_rdata(
    packet: &[u8],
    rdata: &[u8],
    record_type: u16,
    rdata_offset: usize,
) -> Result<Option<String>, ProbeError> {
    Ok(match record_type {
        1 => <[u8; 4]>::try_from(rdata)
            .ok()
            .map(|octets| Ipv4Addr::from(octets).to_string()),
        28 => <[u8; 16]>::try_from(rdata)
            .ok()
            .map(|octets| Ipv6Addr::from(octets).to_string()),
        2 | 5 | 12 => {
            let mut cursor = rdata_offset;

            Some(read_name(packet, &mut cursor, 0)?)
        }
        15 if rdata.len() >= 3 => {
            let preference = read_u16(rdata, 0);
            let exchange = read_name(packet, &mut (rdata_offset + 2), 0)?;

            Some(format!("{preference} {exchange}"))
        }
        16 => Some(decode_txt(rdata)),
        33 if rdata.len() >= 7 => {
            let port = read_u16(rdata, 4);
            let target = read_name(packet, &mut (rdata_offset + 6), 0)?;

            Some(format!("{target}:{port}"))
        }
        _ => None,
    })
}

fn decode_txt(rdata: &[u8]) -> String {
    let mut text = Vec::new();
    let mut offset = 0;

    while offset < rdata.len() {
        let length = usize::from(rdata[offset]);
        offset += 1;
        let end = (offset + length).min(rdata.len());
        text.extend(&rdata[offset..end]);
        offset += length;
    }

    String::from_utf8_lossy(&text).into_owned()
}
