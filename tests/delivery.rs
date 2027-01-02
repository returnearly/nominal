//! Delivery over real sockets: a channel's SMTP server, the `smtp` mailer, and web push.

use std::sync::{Arc, OnceLock};

use app::actions::{PushDeviceInput, subscribe_push_device, test_notification_channel};
use app::enums::NotificationChannelType;
use app::models::{NotificationChannel, PushSubscription};
use app::notifications::WebPushVapid;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::model::create;
use laravel::testing::prelude::*;
use parking_lot::Mutex;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

async fn channel(channel_type: NotificationChannelType, config: Value) -> laravel::Result<NotificationChannel> {
    create!(NotificationChannel {
        name: "Ops",
        channel_type,
        config: config.to_string(),
    })
    .await
}

type Log = Arc<Mutex<String>>;

/// A minimal SMTP server that records everything clients send.
fn smtp_server(listener: TcpListener, reject: bool) -> Log {
    let log = Log::default();
    let shared = log.clone();

    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(smtp_session(stream, shared.clone(), reject));
        }
    });

    log
}

async fn smtp_session(stream: TcpStream, log: Log, reject: bool) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    let mut in_data = false;
    write.write_all(b"220 test ESMTP\r\n").await.unwrap();

    while let Ok(Some(line)) = lines.next_line().await {
        log.lock().push_str(&format!("{line}\n"));

        let reply = if in_data {
            if line != "." {
                continue;
            }
            in_data = false;
            "250 queued\r\n"
        } else if line.starts_with("EHLO") {
            "250-test\r\n250 AUTH PLAIN LOGIN\r\n"
        } else if line.starts_with("AUTH") {
            "235 ok\r\n"
        } else if line.starts_with("RCPT") && reject {
            "550 no such user\r\n"
        } else if line.starts_with("DATA") {
            in_data = true;
            "354 go on\r\n"
        } else if line.starts_with("QUIT") {
            let _ = write.write_all(b"221 bye\r\n").await;
            return;
        } else {
            "250 ok\r\n"
        };

        if write.write_all(reply.as_bytes()).await.is_err() {
            return;
        }
    }
}

#[laravel::test]
async fn mail_channels_deliver_through_their_own_smtp_server(_app: Application) -> laravel::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let log = smtp_server(listener, false);
    let channel = channel(
        NotificationChannelType::Mail,
        json!({
            "to": "ops@example.com",
            "host": "127.0.0.1",
            "port": port,
            "username": "mailer",
            "password": "secret",
            "encryption": "none",
            "from_address": "alerts@example.com",
            "from_name": "Alerts",
        }),
    )
    .await?;

    test_notification_channel(&channel).await?;

    let log = log.lock().clone();
    assert!(
        log.contains(&format!("AUTH PLAIN {}", STANDARD.encode("\0mailer\0secret"))),
        "{log}"
    );
    assert!(log.contains("MAIL FROM:<alerts@example.com>"), "{log}");
    assert!(log.contains("RCPT TO:<ops@example.com>"), "{log}");
    assert!(log.contains("Subject: Nominal: test notification"), "{log}");
    assert!(log.contains("alerts@example.com>"), "{log}");

    Ok(())
}

#[laravel::test]
async fn smtp_rejections_are_errors(_app: Application) -> laravel::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    smtp_server(listener, true);
    let channel = channel(
        NotificationChannelType::Mail,
        json!({ "to": "ops@example.com", "host": "127.0.0.1", "port": port }),
    )
    .await?;

    let error = test_notification_channel(&channel).await.unwrap_err();
    assert!(error.to_string().contains("no such user"), "{error}");

    Ok(())
}

static MAILER: OnceLock<std::net::TcpListener> = OnceLock::new();

fn smtp_app() -> Application {
    let listener = MAILER.get_or_init(|| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    let port = listener.local_addr().unwrap().port().to_string();

    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", port.as_str()),
            ("MAIL_EHLO_DOMAIN", "nominal.example"),
            ("MAIL_FROM_ADDRESS", "noreply@example.com"),
        ])
        .create()
}

#[laravel::test(app = smtp_app)]
async fn the_smtp_mailer_delivers_for_channels_without_a_server(_app: Application) -> laravel::Result<()> {
    let listener = MAILER.get().unwrap().try_clone()?;
    listener.set_nonblocking(true)?;
    let log = smtp_server(TcpListener::from_std(listener)?, false);
    let channel = channel(NotificationChannelType::Mail, json!({ "to": "ops@example.com" })).await?;

    test_notification_channel(&channel).await?;

    let log = log.lock().clone();
    assert!(log.contains("EHLO nominal.example"), "{log}");
    assert!(log.contains("MAIL FROM:<noreply@example.com>"), "{log}");
    assert!(log.contains("RCPT TO:<ops@example.com>"), "{log}");

    Ok(())
}

type Received = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A push service that answers `/gone` with 410 and accepts everything else.
async fn push_service() -> (String, Received) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let received = Received::default();
    let shared = received.clone();

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut bytes = Vec::new();
            let (head, body) = loop {
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).await.unwrap();
                bytes.extend_from_slice(&buffer[..read]);

                if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
                    let length: usize = header(&head, "content-length").parse().unwrap();
                    if bytes.len() >= end + 4 + length {
                        break (head, bytes[end + 4..].to_vec());
                    }
                }
            };
            let status = if head.starts_with("POST /gone") {
                "410 Gone"
            } else {
                "201 Created"
            };
            shared.lock().push((head, body));
            let reply = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
    });

    (base, received)
}

fn header<'a>(head: &'a str, name: &str) -> &'a str {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
        .unwrap_or_else(|| panic!("no {name} header in {head}"))
}

#[laravel::test]
async fn web_push_delivers_an_encrypted_payload_and_forgets_gone_devices(_app: Application) -> laravel::Result<()> {
    let vapid = WebPushVapid::generate(Some("mailto:ops@example.com".into()));
    let channel = channel(NotificationChannelType::Browser, Value::Object(vapid.to_settings())).await?;
    let (base, received) = push_service().await;
    let (keys, auth) = ece::generate_keypair_and_auth_secret().unwrap();

    for path in ["device", "gone"] {
        let device = PushDeviceInput {
            endpoint: format!("{base}/{path}"),
            public_key: URL_SAFE_NO_PAD.encode(keys.pub_as_raw().unwrap()),
            auth_token: URL_SAFE_NO_PAD.encode(auth),
            ..PushDeviceInput::default()
        };
        subscribe_push_device(&channel, device, None).await?;
    }

    test_notification_channel(&channel).await?;

    let (head, body) = received
        .lock()
        .iter()
        .find(|(head, _)| head.starts_with("POST /device"))
        .cloned()
        .expect("the device received a push");
    assert_eq!(header(&head, "content-encoding"), "aes128gcm");
    assert_eq!(header(&head, "ttl"), "3600");

    let authorization = header(&head, "authorization");
    let (jwt, key) = authorization
        .strip_prefix("vapid t=")
        .unwrap()
        .split_once(", k=")
        .unwrap();
    assert_eq!(key, vapid.public_key);
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1).unwrap()).unwrap())?;
    assert_eq!(claims["sub"], "mailto:ops@example.com");
    assert_eq!(claims["aud"], "http://127.0.0.1");

    let payload: Value = serde_json::from_slice(&ece::decrypt(&keys.raw_components().unwrap(), &auth, &body).unwrap())?;
    assert_eq!(payload["title"], "Nominal: test notification");
    assert_eq!(payload["url"], "http://nominal.test/admin");

    let left = PushSubscription::query().get().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].endpoint, format!("{base}/device"));

    Ok(())
}
