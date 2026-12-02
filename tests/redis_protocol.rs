use app::checking::{RedisProtocol, RespValue};

fn pairs(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn encodes_redis_commands_as_resp_arrays() {
    assert_eq!(RedisProtocol::encode(&["PING"]), b"*1\r\n$4\r\nPING\r\n");
    assert_eq!(
        RedisProtocol::encode(&["AUTH", "secret"]),
        b"*2\r\n$4\r\nAUTH\r\n$6\r\nsecret\r\n"
    );
    assert_eq!(
        RedisProtocol::encode(&["AUTH", "default", "secret"]),
        b"*3\r\n$4\r\nAUTH\r\n$7\r\ndefault\r\n$6\r\nsecret\r\n"
    );
}

#[test]
fn encodes_bulk_string_lengths_in_bytes() {
    assert_eq!(
        RedisProtocol::encode(&["SET", "k", "é"]),
        "*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$2\r\né\r\n".as_bytes()
    );
}

#[tokio::test]
async fn decodes_simple_strings_integers_bulk_strings_and_arrays() {
    let mut stream: &[u8] = b"+PONG\r\n:12\r\n$5\r\nhello\r\n*2\r\n$3\r\nfoo\r\n$3\r\nbar\r\n$-1\r\n";

    assert_eq!(
        RedisProtocol::decode(&mut stream).await.unwrap(),
        RespValue::String("PONG".into())
    );
    assert_eq!(
        RedisProtocol::decode(&mut stream).await.unwrap(),
        RespValue::Integer(12)
    );
    assert_eq!(
        RedisProtocol::decode(&mut stream).await.unwrap(),
        RespValue::String("hello".into())
    );
    assert_eq!(
        RedisProtocol::decode(&mut stream).await.unwrap(),
        RespValue::Array(vec![RespValue::String("foo".into()), RespValue::String("bar".into())])
    );
    assert_eq!(RedisProtocol::decode(&mut stream).await.unwrap(), RespValue::Null);
}

#[tokio::test]
async fn decodes_bulk_strings_containing_crlf() {
    let mut stream: &[u8] = b"$8\r\nab\r\ncd\r\n\r\n";

    assert_eq!(
        RedisProtocol::decode(&mut stream).await.unwrap(),
        RespValue::String("ab\r\ncd\r\n".into())
    );
}

#[tokio::test]
async fn errors_when_redis_returns_an_error() {
    let mut stream: &[u8] = b"-NOAUTH Authentication required.\r\n";

    let error = RedisProtocol::decode(&mut stream).await.unwrap_err();

    assert_eq!(error.to_string(), "NOAUTH Authentication required.");
}

#[tokio::test]
async fn errors_when_the_connection_closes() {
    let mut stream: &[u8] = b"";

    assert!(RedisProtocol::decode(&mut stream).await.is_err());
}

#[test]
fn parses_info_payloads_and_tokenizes_commands() {
    let info = "# Server\r\nredis_version:7.2.4\r\nredis_mode:standalone\r\n\r\n# Clients\r\nconnected_clients:3\r\n";

    assert_eq!(
        RedisProtocol::parse_info(info),
        pairs(&[
            ("redis_version", "7.2.4"),
            ("redis_mode", "standalone"),
            ("connected_clients", "3"),
        ])
    );
    assert_eq!(RedisProtocol::tokenize("INFO server"), vec!["INFO", "server"]);
    assert_eq!(
        RedisProtocol::tokenize(r#"SET key "hello world""#),
        vec!["SET", "key", "hello world"]
    );
}

#[test]
fn converts_replies_to_json() {
    let reply = RespValue::Array(vec![
        RespValue::Integer(1),
        RespValue::Null,
        RespValue::String("x".into()),
    ]);

    assert_eq!(reply.to_json(), serde_json::json!([1, null, "x"]));
}
