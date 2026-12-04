//! Local LAN IPv4 detection and privacy-preserving UDP discovery by ID or pairing code tag.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket as StdUdpSocket},
    time::Duration,
};
use tokio::{net::UdpSocket, task::JoinHandle, time::timeout};

use crate::state::SharedApp;

/// UDP port used only for resolving local IDs or hashed pairing code tags on the same LAN.
pub const DISCOVERY_PORT: u16 = 47991;
const LOOKUP_PREFIX: &str = "NEXUSDESK_LOOKUP:";
const FOUND_PREFIX: &str = "NEXUSDESK_FOUND:";
const CODE_LOOKUP_PREFIX: &str = "NEXUSDESK_CODE:";
const CODE_FOUND_PREFIX: &str = "NEXUSDESK_FOUND_CODE:";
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

/// Derives a short one-way LAN lookup tag from a pairing code without exposing the raw code on UDP broadcast.
pub fn code_lookup_tag(code: &str) -> Result<String> {
    let key = nexus_core::pairing_key(code)?;
    let mut hasher = Sha256::new();
    hasher.update(b"nexusdesk-lan-find:");
    hasher.update(key);
    let digest = hasher.finalize();
    Ok(hex::encode(&digest[..8]))
}

/// Runs the UDP responder loop for 9-digit LAN IDs and hashed pairing-code lookups.
pub async fn serve_lan_discovery_on<F>(socket: UdpSocket, device_id: String, current_code: F)
where
    F: Fn() -> Option<String>,
{
    let expected_id = format!("{LOOKUP_PREFIX}{device_id}");
    let reply_id = format!("{FOUND_PREFIX}{device_id}");
    let mut buf = [0u8; 128];

    while let Ok((len, peer)) = socket.recv_from(&mut buf).await {
        let Ok(text) = std::str::from_utf8(&buf[..len]) else {
            continue;
        };
        let msg = text.trim();
        if msg == expected_id {
            let _ = socket.send_to(reply_id.as_bytes(), peer).await;
            continue;
        }
        if let Some(tag) = msg.strip_prefix(CODE_LOOKUP_PREFIX) {
            if let Some(code) = current_code() {
                if code_lookup_tag(&code).ok().as_deref() == Some(tag) {
                    let reply = format!("{CODE_FOUND_PREFIX}{tag}");
                    let _ = socket.send_to(reply.as_bytes(), peer).await;
                }
            }
        }
    }
}

/// Starts the LAN responder on `0.0.0.0:DISCOVERY_PORT` (non-fatal if the UDP port is busy).
pub fn spawn_lan_discovery(app: SharedApp, device_id: String) -> JoinHandle<()> {
    tokio::spawn(async move {
        let Ok(socket) = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await else {
            return;
        };
        serve_lan_discovery_on(socket, device_id, move || {
            app.inner.lock().ok().map(|inner| inner.code.clone())
        })
        .await;
    })
}

async fn broadcast_and_wait(
    query: &str,
    expected_reply: &str,
    discovery_port: u16,
) -> Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.set_broadcast(true)?;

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
    .context("No se encontró ningún equipo activo en tu red local. Verifica el código, que NexusDesk esté abierto en el otro equipo, o introduce su IP manual.")??;

    Ok(matched)
}

/// Broadcasts a 9-digit ID lookup to the local network and returns the responding host's IP.
pub async fn resolve_lan_id_on_port(id: &str, discovery_port: u16) -> Result<IpAddr> {
    let query = format!("{LOOKUP_PREFIX}{id}");
    let expected_reply = format!("{FOUND_PREFIX}{id}");
    broadcast_and_wait(&query, &expected_reply, discovery_port).await
}

/// Broadcasts a one-way code hash tag to find the LAN host matching `code`.
pub async fn resolve_by_code_on_port(code: &str, discovery_port: u16) -> Result<IpAddr> {
    let tag = code_lookup_tag(code)?;
    let query = format!("{CODE_LOOKUP_PREFIX}{tag}");
    let expected_reply = format!("{CODE_FOUND_PREFIX}{tag}");
    broadcast_and_wait(&query, &expected_reply, discovery_port).await
}

/// Resolves the destination host from an optional IP/LAN-ID or directly from the pairing code on LAN.
pub async fn resolve_target(address: Option<&str>, code: &str) -> Result<IpAddr> {
    if let Some(raw) = address.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(ip) = raw.parse::<IpAddr>() {
            return Ok(ip);
        }
        if let Some(id) = parse_lan_id(raw) {
            return resolve_lan_id_on_port(&id, DISCOVERY_PORT).await;
        }
        bail!("Introduce una IP LAN / Tailscale válida o el ID de 9 dígitos del receptor");
    }

    resolve_by_code_on_port(code, DISCOVERY_PORT).await
}
