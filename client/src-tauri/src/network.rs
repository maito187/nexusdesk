//! Local LAN IPv4 detection and UDP local-network ID discovery.

use anyhow::{bail, Context, Result};
use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket as StdUdpSocket},
    time::Duration,
};
use tokio::{net::UdpSocket, task::JoinHandle, time::timeout};

/// UDP port used only for resolving 9-digit local IDs on the same LAN broadcast domain.
pub const DISCOVERY_PORT: u16 = 47991;
const LOOKUP_PREFIX: &str = "NEXUSDESK_LOOKUP:";
const FOUND_PREFIX: &str = "NEXUSDESK_FOUND:";
const DISCOVERY_TIMEOUT: Duration = Duration::from_millis(1500);

fn is_usable_ipv4(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() && !ip.is_multicast()
}

fn address_priority(ip: Ipv4Addr) -> u8 {
    let octets = ip.octets();
    match octets {
        [192, 168, ..] => 0,
        [172, b, ..] if (16..=31).contains(&b) => 1,
        [10, ..] => 2,
        [100, b, ..] if (64..=127).contains(&b) => 3, // Tailscale / CGNAT
        _ => 4,
    }
}

/// Returns usable local IPv4 addresses ordered with private LAN subnets first.
pub fn local_ipv4_addresses() -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(hostname) = std::env::var("COMPUTERNAME") {
        if let Ok(addrs) = (hostname.as_str(), 0).to_socket_addrs() {
            for addr in addrs {
                if let SocketAddr::V4(v4) = addr {
                    let ip = *v4.ip();
                    if is_usable_ipv4(ip) && seen.insert(ip) {
                        found.push(ip);
                    }
                }
            }
        }
    }

    if let Ok(sock) = StdUdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:80").is_ok() {
            if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                let ip = *v4.ip();
                if is_usable_ipv4(ip) && seen.insert(ip) {
                    found.push(ip);
                }
            }
        }
    }

    found.sort_by_key(|ip| address_priority(*ip));
    found.into_iter().map(|ip| ip.to_string()).collect()
}

/// Extracts a normalized 9-digit local ID when the input is formatted like `123 456 789` or `123456789`.
pub fn parse_lan_id(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() == 9 && digits.chars().all(|c| c.is_ascii_digit()) {
        Some(digits)
    } else {
        None
    }
}

/// Runs the UDP responder loop for 9-digit LAN ID lookups on a bound socket.
pub async fn serve_lan_discovery_on(socket: UdpSocket, device_id: String) {
    let expected = format!("{LOOKUP_PREFIX}{device_id}");
    let reply = format!("{FOUND_PREFIX}{device_id}");
    let mut buf = [0u8; 128];

    while let Ok((len, peer)) = socket.recv_from(&mut buf).await {
        if let Ok(text) = std::str::from_utf8(&buf[..len]) {
            if text.trim() == expected {
                let _ = socket.send_to(reply.as_bytes(), peer).await;
            }
        }
    }
}

/// Starts the LAN ID responder on `0.0.0.0:DISCOVERY_PORT` (non-fatal if the UDP port is busy).
pub fn spawn_lan_discovery(device_id: String) -> JoinHandle<()> {
    tokio::spawn(async move {
        let Ok(socket) = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await else {
            return;
        };
        serve_lan_discovery_on(socket, device_id).await;
    })
}

/// Broadcasts a 9-digit ID lookup to the local network and returns the responding host's IP.
pub async fn resolve_lan_id_on_port(id: &str, discovery_port: u16) -> Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.set_broadcast(true)?;

    let query = format!("{LOOKUP_PREFIX}{id}");
    let expected_reply = format!("{FOUND_PREFIX}{id}");

    let mut targets: Vec<SocketAddr> = vec![
        SocketAddr::from((Ipv4Addr::BROADCAST, discovery_port)),
        SocketAddr::from((Ipv4Addr::LOCALHOST, discovery_port)),
    ];
    for ip_str in local_ipv4_addresses() {
        if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
            let [a, b, c, _] = ip.octets();
            targets.push(SocketAddr::from((
                Ipv4Addr::new(a, b, c, 255),
                discovery_port,
            )));
        }
    }

    for target in targets {
        let _ = socket.send_to(query.as_bytes(), target).await;
    }

    let mut buf = [0u8; 128];
    let matched = timeout(DISCOVERY_TIMEOUT, async {
        loop {
            let (len, peer) = socket.recv_from(&mut buf).await?;
            if let Ok(text) = std::str::from_utf8(&buf[..len]) {
                if text.trim() == expected_reply {
                    return Ok::<IpAddr, anyhow::Error>(peer.ip());
                }
            }
        }
    })
    .await
    .context("No se encontró ningún receptor activo con ese ID en tu red local. Asegúrate de pulsar 'Iniciar receptor' en el otro equipo o usa su IP LAN (ej. 192.168.x.x).")??;

    Ok(matched)
}

/// Resolves either a literal IPv4/IPv6 address or a 9-digit LAN ID on the local network.
pub async fn resolve_target_ip(address: &str) -> Result<IpAddr> {
    let trimmed = address.trim();
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(ip);
    }

    if let Some(id) = parse_lan_id(trimmed) {
        return resolve_lan_id_on_port(&id, DISCOVERY_PORT).await;
    }

    bail!(
        "Introduce una IP LAN / Tailscale válida o el ID de 9 dígitos del receptor en tu red local"
    )
}
