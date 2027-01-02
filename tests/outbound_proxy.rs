use std::sync::OnceLock;

use app::actions::{CheckMonitor, test_notification_channel};
use app::enums::{MonitorType, NotificationChannelType};
use app::models::{Monitor, NotificationChannel};
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

static PROXY: OnceLock<std::net::TcpListener> = OnceLock::new();

fn proxied_app() -> Application {
    let listener = PROXY.get_or_init(|| std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    let url = format!("socks5h://{}", listener.local_addr().unwrap());

    app::testing::configure()
        .with_envs([("NOMINAL_PROXY_URL", url.as_str()), ("NO_PROXY", ""), ("no_proxy", "")])
        .create()
}

/// Serves one SOCKS5 connection and answers the request inside it. Returns the requested host.
async fn serve(listener: &TcpListener) -> String {
    let (mut socket, _): (TcpStream, _) = listener.accept().await.unwrap();
    let mut greeting = [0; 2];
    socket.read_exact(&mut greeting).await.unwrap();
    assert_eq!(greeting[0], 5);
    let mut methods = vec![0; greeting[1] as usize];
    socket.read_exact(&mut methods).await.unwrap();
    socket.write_all(&[5, 0]).await.unwrap();

    let mut head = [0; 5];
    socket.read_exact(&mut head).await.unwrap();
    let mut host = vec![0; head[4] as usize + 2];
    socket.read_exact(&mut host).await.unwrap();
    host.truncate(host.len() - 2);
    socket.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).await.unwrap();

    let mut request = [0; 4096];
    let _ = socket.read(&mut request).await.unwrap();
    socket
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
        .await
        .unwrap();

    String::from_utf8(host).unwrap()
}

#[laravel::test(app = proxied_app)]
async fn checks_and_webhooks_use_the_configured_socks_proxy(_app: Application) -> laravel::Result<()> {
    let listener = PROXY.get().unwrap().try_clone()?;
    listener.set_nonblocking(true)?;
    let listener = TcpListener::from_std(listener)?;

    let channel = create!(NotificationChannel {
        name: "Ops",
        channel_type: NotificationChannelType::Webhook,
        config: r#"{"url":"http://hooks.invalid/in"}"#,
    })
    .await?;
    let (sent, host) = tokio::join!(test_notification_channel(&channel), serve(&listener));
    sent?;
    assert_eq!(host, "hooks.invalid");

    let monitor = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "http://api.invalid/health",
    })
    .await?;
    let checker = laravel::resolve::<CheckMonitor>().await?;
    let (result, host) = tokio::join!(checker.probe(&monitor, &[]), serve(&listener));
    assert!(result.connected, "{:?}", result.message);
    assert_eq!(host, "api.invalid");

    Ok(())
}
