use crate::{
    common_ports::MOST_COMMON_PORTS_100,
    model::{Port, Subdomain},
};
use std::net::SocketAddr;
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

pub async fn scan_ports(mut subdomain: Subdomain) -> Subdomain {
    let socket_addresses: Vec<SocketAddr> =
        match tokio::net::lookup_host(format!("{}:1024", subdomain.domain)).await {
            Ok(addrs) => addrs.collect(),
            Err(_) => return subdomain,
        };

    if socket_addresses.is_empty() {
        return subdomain;
    }

    let mut handles = Vec::new();
    for port in MOST_COMMON_PORTS_100 {
        let addr = socket_addresses[0];
        let port = *port;
        handles.push(tokio::spawn(async move { scan_port(addr, port).await }));
    }

    let mut open_ports = Vec::new();
    for handle in handles {
        if let Ok(port) = handle.await {
            if port.is_open {
                open_ports.push(port);
            }
        }
    }

    subdomain.open_ports = open_ports;
    subdomain
}

async fn scan_port(mut socket_address: SocketAddr, port: u16) -> Port {
    let connect_timeout = Duration::from_secs(3);
    socket_address.set_port(port);

    let is_open = timeout(connect_timeout, TcpStream::connect(socket_address))
        .await
        .map(|res| res.is_ok())
        .unwrap_or(false);

    Port { port, is_open }
}
