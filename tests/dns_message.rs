use app::checking::{DnsMessage, DnsResponse};
use app::enums::DnsQueryType;

fn header(id: u16, flags: u16, questions: u16, answers: u16) -> Vec<u8> {
    [id, flags, questions, answers, 0, 0]
        .iter()
        .flat_map(|field| field.to_be_bytes())
        .collect()
}

fn record(record_type: u16, rdata: &[u8]) -> Vec<u8> {
    let mut record = vec![0xc0, 0x0c];
    record.extend(record_type.to_be_bytes());
    record.extend(1u16.to_be_bytes());
    record.extend(60u32.to_be_bytes());
    record.extend(u16::try_from(rdata.len()).unwrap().to_be_bytes());
    record.extend(rdata);
    record
}

fn response(name: &str, query_type: DnsQueryType, records: &[Vec<u8>]) -> DnsResponse {
    let query = DnsMessage::query(name, query_type, 7).unwrap();
    let mut packet = header(7, 0x8180, 1, u16::try_from(records.len()).unwrap());
    packet.extend(&query[12..]);

    for record in records {
        packet.extend(record);
    }

    DnsMessage::parse(&packet).unwrap()
}

#[test]
fn encodes_a_dns_question_and_parses_an_a_answer() {
    let query = DnsMessage::query("example.com", DnsQueryType::A, 0x1234).unwrap();
    let mut packet = header(0x1234, 0x8180, 1, 1);
    packet.extend(&query[12..]);
    packet.extend(record(1, &[93, 184, 216, 34]));

    let parsed = DnsMessage::parse(&packet).unwrap();

    assert_eq!(parsed.rcode, "NOERROR");
    assert_eq!(parsed.answers, vec!["93.184.216.34".to_string()]);
}

#[test]
fn encodes_the_query_header_and_question_on_the_wire() {
    let query = DnsMessage::query("example.com.", DnsQueryType::Aaaa, 0x1234).unwrap();

    assert_eq!(
        query,
        b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x1c\x00\x01".to_vec()
    );
}

#[test]
fn parses_nxdomain_responses_without_answers() {
    let query = DnsMessage::query("missing.example", DnsQueryType::A, 1).unwrap();
    let mut packet = header(1, 0x8183, 1, 0);
    packet.extend(&query[12..]);

    assert_eq!(
        DnsMessage::parse(&packet).unwrap(),
        DnsResponse {
            rcode: "NXDOMAIN".to_string(),
            answers: vec![],
        }
    );
}

#[test]
fn reverses_ipv4_ptr_query_names() {
    assert_eq!(
        DnsMessage::query_name("1.2.3.4", DnsQueryType::Ptr).unwrap(),
        "4.3.2.1.in-addr.arpa"
    );
}

#[test]
fn reverses_ipv6_ptr_query_names_by_nibble() {
    let name = DnsMessage::query_name("2001:db8::1", DnsQueryType::Ptr).unwrap();

    assert_eq!(
        name,
        "1.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.8.b.d.0.1.0.0.2.ip6.arpa"
    );
}

#[test]
fn leaves_non_ip_ptr_names_and_other_types_alone() {
    assert_eq!(
        DnsMessage::query_name("host.example.", DnsQueryType::Ptr).unwrap(),
        "host.example"
    );
    assert_eq!(
        DnsMessage::query_name(" example.com. ", DnsQueryType::Mx).unwrap(),
        "example.com"
    );
    assert!(DnsMessage::query_name("  ", DnsQueryType::A).is_err());
}

#[test]
fn decodes_aaaa_cname_mx_txt_and_srv_records() {
    let mut ipv6 = [0u8; 16];
    ipv6[..4].copy_from_slice(&[0x20, 0x01, 0x0d, 0xb8]);
    ipv6[15] = 1;

    let cname = b"\x03www\xc0\x0c".to_vec();
    let mut mx = 10u16.to_be_bytes().to_vec();
    mx.extend(b"\x04mail\xc0\x0c");
    let txt = b"\x05hello\x06 world".to_vec();
    let mut srv = Vec::new();
    srv.extend(1u16.to_be_bytes());
    srv.extend(5u16.to_be_bytes());
    srv.extend(5060u16.to_be_bytes());
    srv.extend(b"\x03sip\xc0\x0c");

    let parsed = response(
        "example.com",
        DnsQueryType::A,
        &[
            record(28, &ipv6),
            record(5, &cname),
            record(15, &mx),
            record(16, &txt),
            record(33, &srv),
            record(99, b"ignored"),
        ],
    );

    assert_eq!(
        parsed.answers,
        vec![
            "2001:db8::1",
            "www.example.com",
            "10 mail.example.com",
            "hello world",
            "sip.example.com:5060",
        ]
    );
}

#[test]
fn rejects_truncated_packets() {
    assert!(DnsMessage::parse(&[0, 1, 2]).is_err());
}
