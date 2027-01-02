//! Sentry's client is process-wide, so one test walks through every case in order.

use app::config::services::Sentry;
use laravel::Application;
use laravel::testing::MakesConsoleRequests;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn app(envs: &[(&str, &str)]) -> Application {
    app::testing::unrefreshed().with_envs(envs.iter().copied()).create()
}

async fn config(app: &Application) -> Sentry {
    app.scope(async || laravel::config().section::<Sentry>().clone()).await
}

/// Accepts one request and returns what was sent.
async fn receive(listener: TcpListener) -> String {
    let (mut stream, _) = listener.accept().await.unwrap();
    let mut received = Vec::new();
    let mut buffer = [0; 4096];

    loop {
        let read = stream.read(&mut buffer).await.unwrap();
        received.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&received);

        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .filter_map(|line| line.to_lowercase().strip_prefix("content-length:").map(str::to_owned))
                .find_map(|length| length.trim().parse::<usize>().ok())
                .unwrap_or(0);

            if body.len() >= length {
                break;
            }
        }

        if read == 0 {
            break;
        }
    }

    stream
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}")
        .await
        .unwrap();

    String::from_utf8_lossy(&received).into_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sentry_reports_only_when_configured() {
    let off = app(&[]);
    assert_eq!(config(&off).await.dsn, None);
    assert_eq!(config(&off).await.environment, "testing");
    assert_eq!(config(&off).await.traces_sample_rate, None);
    off.command("sentry:test").await.assert_failed();

    let invalid = app(&[("SENTRY_DSN", "not a dsn")]);
    invalid.command("sentry:test").await.assert_failed();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dsn = format!("http://public@{}/42", listener.local_addr().unwrap());
    let received = tokio::spawn(receive(listener));

    let on = app(&[
        ("SENTRY_LARAVEL_DSN", &dsn),
        ("SENTRY_DSN", "http://other@127.0.0.1:9/1"),
        ("SENTRY_ENVIRONMENT", "staging"),
    ]);
    assert_eq!(config(&on).await.dsn.as_deref(), Some(dsn.as_str()));

    on.scope(async || {
        laravel::report(laravel::Error::msg("the disk is on fire"));
        assert!(tokio::task::block_in_place(app::reporting::flush));
    })
    .await;

    let request = tokio::time::timeout(std::time::Duration::from_secs(10), received)
        .await
        .expect("Sentry received an event")
        .unwrap();
    assert!(request.contains("/api/42/envelope/"), "{request}");
    assert!(request.contains("the disk is on fire"), "{request}");
    assert!(request.contains("staging"), "{request}");
}
