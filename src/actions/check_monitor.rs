use std::sync::Arc;

use laravel::container::singleton;

use super::{
    CheckDatabase, CheckDns, CheckHeartbeat, CheckHttp, CheckPing, CheckTcp, CheckTls, CheckUdp, CheckWebSocket,
    EvaluateCheckConditions, LookupDomainExpiration,
};
use crate::checking::{
    DatabaseTransport, DialerCertificateReader, DnsTransport, DomainExpirationReader, IcmpThenTcpPingTransport,
    PingTransport, ProbeResult, ProxyConfig, RdapThenWhoisDomainExpirationReader, RespRedisTransport,
    SqlxMysqlTransport, SqlxPostgresTransport, StreamDialer, StreamTcpTransport, StreamTlsTransport,
    StreamWebSocketTransport, TcpTransport, TlsCertificateReader, TlsTransport, TokioStreamDialer, TokioUdpTransport,
    UdpDnsTransport, UdpTransport, WebSocketTransport,
};
use crate::enums::MonitorType;
use crate::models::Monitor;

/// Every network boundary a check crosses; swap any field for a fake in tests.
#[derive(Clone)]
pub struct CheckTransports {
    pub ping: Arc<dyn PingTransport>,
    pub tcp: Arc<dyn TcpTransport>,
    pub udp: Arc<dyn UdpTransport>,
    pub tls: Arc<dyn TlsTransport>,
    pub web_socket: Arc<dyn WebSocketTransport>,
    pub dns: Arc<dyn DnsTransport>,
    pub mysql: Arc<dyn DatabaseTransport>,
    pub redis: Arc<dyn DatabaseTransport>,
    pub postgres: Arc<dyn DatabaseTransport>,
    pub certificates: Arc<dyn TlsCertificateReader>,
    pub domains: Arc<dyn DomainExpirationReader>,
    pub proxy: ProxyConfig,
}

impl Default for CheckTransports {
    fn default() -> Self {
        let dialer: Arc<dyn StreamDialer> = Arc::new(TokioStreamDialer);

        Self {
            ping: Arc::new(IcmpThenTcpPingTransport),
            tcp: Arc::new(StreamTcpTransport::new(dialer.clone())),
            udp: Arc::new(TokioUdpTransport),
            tls: Arc::new(StreamTlsTransport::new(dialer.clone())),
            web_socket: Arc::new(StreamWebSocketTransport::new(dialer.clone())),
            dns: Arc::new(UdpDnsTransport),
            mysql: Arc::new(SqlxMysqlTransport),
            redis: Arc::new(RespRedisTransport::new(dialer.clone())),
            postgres: Arc::new(SqlxPostgresTransport),
            certificates: Arc::new(DialerCertificateReader::new(dialer)),
            domains: Arc::new(RdapThenWhoisDomainExpirationReader::default()),
            proxy: ProxyConfig::default(),
        }
    }
}

/// Runs one check for a monitor with the runner matching its type.
#[derive(Clone)]
pub struct CheckMonitor {
    http: CheckHttp,
    ping: CheckPing,
    tcp: CheckTcp,
    dns: CheckDns,
    tls: CheckTls,
    heartbeat: CheckHeartbeat,
    udp: CheckUdp,
    web_socket: CheckWebSocket,
    database: CheckDatabase,
}

impl Default for CheckMonitor {
    fn default() -> Self {
        Self::new(CheckTransports::default())
    }
}

impl CheckMonitor {
    pub fn new(transports: CheckTransports) -> Self {
        let conditions = EvaluateCheckConditions::new(LookupDomainExpiration::new(transports.domains));

        Self {
            http: CheckHttp::new(conditions.clone(), transports.certificates, transports.proxy),
            ping: CheckPing::new(conditions.clone(), transports.ping),
            tcp: CheckTcp::new(conditions.clone(), transports.tcp),
            dns: CheckDns::new(conditions.clone(), transports.dns),
            tls: CheckTls::new(conditions.clone(), transports.tls),
            heartbeat: CheckHeartbeat,
            udp: CheckUdp::new(conditions.clone(), transports.udp),
            web_socket: CheckWebSocket::new(conditions.clone(), transports.web_socket),
            database: CheckDatabase::new(conditions, transports.mysql, transports.redis, transports.postgres),
        }
    }

    /// Load the monitor's conditions if needed, then probe it.
    ///
    /// # Errors
    ///
    /// Returns an error only when the conditions can't be loaded; probe failures are reported in the result.
    pub async fn handle(&self, monitor: &mut Monitor) -> laravel::Result<ProbeResult> {
        monitor.load_missing(Monitor::conditions).await?;

        let mut conditions: Vec<_> = monitor.conditions.iter().collect();
        conditions.sort_by_key(|condition| condition.sort);
        let expressions: Vec<String> = conditions
            .iter()
            .map(|condition| condition.expression.clone())
            .collect();

        Ok(self.probe(monitor, &expressions).await)
    }

    /// Probe the monitor against the given condition expressions without touching the database.
    pub async fn probe(&self, monitor: &Monitor, expressions: &[String]) -> ProbeResult {
        match monitor.monitor_type {
            MonitorType::Http | MonitorType::GraphQl => self.http.handle(monitor, expressions).await,
            MonitorType::Ping => self.ping.handle(monitor, expressions).await,
            MonitorType::Tcp => self.tcp.handle(monitor, expressions).await,
            MonitorType::Dns => self.dns.handle(monitor, expressions).await,
            MonitorType::Tls => self.tls.handle(monitor, expressions).await,
            MonitorType::Heartbeat => self.heartbeat.handle(monitor),
            MonitorType::Udp => self.udp.handle(monitor, expressions).await,
            MonitorType::WebSocket => self.web_socket.handle(monitor, expressions).await,
            MonitorType::Mysql | MonitorType::Redis | MonitorType::Postgres => {
                self.database.handle(monitor, expressions).await
            }
        }
    }
}

/// Jobs inject the checker, so tests can swap in one built from fake transports.
#[singleton]
async fn check_monitor() -> laravel::Result<CheckMonitor> {
    Ok(CheckMonitor::new(CheckTransports {
        proxy: ProxyConfig::current(),
        ..CheckTransports::default()
    }))
}
