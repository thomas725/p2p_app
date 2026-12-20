//! NAT-PMP (RFC 6886) / PCP (RFC 6887) port-mapping fallback when `UPnP`
//! `IGD` is unavailable.
//!
//! The swarm's `UPnP` behaviour maps listen ports via `IGD`; on routers without
//! IGD it emits `GatewayNotFound`, and the swarm handler then runs this
//! module: for each listen port it requests a NAT-PMP mapping (TCP and/or
//! UDP, lifetime [`MAPPING_LIFETIME_SECS`]), falling back to a minimal PCP
//! MAP request when NAT-PMP yields nothing. Successes are recorded through
//! the same `net_diag` `UPnP` surfacing (`record_upnp_mapped`) the `IGD` path
//! uses, and returned so the caller can advertise + probe them exactly like
//! IGD-mapped addresses. A detached renewal loop re-arms the mappings at
//! half-life until [`stop`] bumps the generation (node stop or a newer
//! fallback attempt supersedes it).
//!
//! Best-effort by design: every failure is logged/status-recorded and no
//! error escapes to the swarm loop.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, Ordering, fence};
use std::time::Duration;

use libp2p::Multiaddr;
use libp2p::multiaddr::Protocol;
pub use natpmp::Protocol as NatPmpProtocol;
use natpmp::Response;

/// Requested mapping lifetime (seconds); renewed at half-life.
const MAPPING_LIFETIME_SECS: u32 = 3600;
/// Floor/cap for the renewal sleep, so a zero/short gateway lifetime cannot
/// spin, and a long one still refreshes within the hour.
const MIN_RENEW_SECS: u64 = 60;
const MAX_RENEW_SECS: u64 = 1800;
/// Delay before retrying when an attempt mapped nothing.
const RETRY_DELAY_SECS: u64 = 300;

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// `(protocol, port, local display addr)` triples to map for the given
/// listen addresses: IPv4 TCP/UDP ports, deduplicated, port 0 skipped.
/// NAT-PMP is IPv4-only.
#[must_use]
pub fn mapping_targets(addrs: &[Multiaddr]) -> Vec<(NatPmpProtocol, u16, String)> {
    let mut targets: Vec<(NatPmpProtocol, u16, String)> = Vec::new();
    for addr in addrs {
        let mut proto = None;
        let mut port = None;
        let mut ipv4 = false;
        for p in addr {
            match p {
                Protocol::Ip4(_) => ipv4 = true,
                Protocol::Tcp(_) => proto = Some(NatPmpProtocol::TCP),
                Protocol::Udp(_) => proto = Some(NatPmpProtocol::UDP),
                _ => {}
            }
            if let Protocol::Tcp(p) | Protocol::Udp(p) = p {
                port = Some(p);
            }
        }
        if ipv4
            && let (Some(proto), Some(port)) = (proto, port)
            && port != 0
            && !targets.iter().any(|(p, pt, _)| *p == proto && *pt == port)
        {
            targets.push((proto, port, addr.to_string()));
        }
    }
    targets
}

/// External multiaddr for a granted mapping (`/ip4/<ip>/<tcp|udp>/<port>`).
#[must_use]
pub fn external_multiaddr(ip: Ipv4Addr, proto: NatPmpProtocol, port: u16) -> Multiaddr {
    let mut addr = Multiaddr::from(Protocol::Ip4(ip));
    addr.push(match proto {
        NatPmpProtocol::TCP => Protocol::Tcp(port),
        NatPmpProtocol::UDP => Protocol::Udp(port),
    });
    addr
}

/// One mapping attempt for every target port. Returns `(local, external)`
/// string pairs for the successes (already recorded in `net_diag`), plus
/// the granted lifetime of the first success, if any.
pub async fn attempt(addrs: &[Multiaddr]) -> (Vec<(String, String)>, Option<Duration>) {
    let targets = mapping_targets(addrs);
    if targets.is_empty() {
        return (Vec::new(), None);
    }
    let Ok(mut client) = natpmp::new_tokio_natpmp().await else {
        crate::net_diag::record_upnp_status("NAT-PMP fallback: no gateway");
        return (Vec::new(), None);
    };
    let mut mapped = Vec::new();
    let mut lifetime = None;
    for (proto, port, local) in targets {
        if let Ok(ext) = map_one(&mut client, proto, port, &local).await {
            let (local, external, granted) = ext;
            if lifetime.is_none() {
                lifetime = Some(granted);
            }
            crate::net_diag::record_upnp_mapped(&local, &external);
            mapped.push((local, external));
        }
    }
    if mapped.is_empty() {
        crate::net_diag::record_upnp_status("NAT-PMP fallback failed");
    }
    (mapped, lifetime)
}

async fn map_one(
    client: &mut natpmp::NatpmpAsync<tokio::net::UdpSocket>,
    proto: NatPmpProtocol,
    port: u16,
    local: &str,
) -> natpmp::Result<(String, String, Duration)> {
    client
        .send_port_mapping_request(proto, port, port, MAPPING_LIFETIME_SECS)
        .await?;
    let (Response::UDP(resp) | Response::TCP(resp)) = client.read_response_or_retry().await? else {
        return Err(natpmp::Error::NATPMP_ERR_UNDEFINEDERROR);
    };
    client.send_public_address_request().await?;
    let Response::Gateway(gateway) = client.read_response_or_retry().await? else {
        return Err(natpmp::Error::NATPMP_ERR_UNDEFINEDERROR);
    };
    let external = external_multiaddr(*gateway.public_address(), proto, resp.public_port());
    Ok((local.to_owned(), external.to_string(), *resp.lifetime()))
}

/// PCP MAP request packet (RFC 6887, 60 bytes, no options).
///
/// Suggested external port mirrors the internal port; suggested external
/// IP is all-zeros ("no preference").
#[must_use]
pub fn pcp_map_request(
    lifetime_secs: u32,
    client_ip: Ipv4Addr,
    proto: NatPmpProtocol,
    internal_port: u16,
    nonce: [u8; 12],
) -> [u8; 60] {
    let mut req = [0_u8; 60];
    req[0] = 2; // version
    req[1] = 1; // R=0, opcode MAP
    req[4..8].copy_from_slice(&lifetime_secs.to_be_bytes());
    req[8..24].copy_from_slice(&ipv4_mapped(client_ip));
    req[24..36].copy_from_slice(&nonce);
    req[36] = match proto {
        NatPmpProtocol::TCP => 6,
        NatPmpProtocol::UDP => 17,
    };
    req[40..42].copy_from_slice(&internal_port.to_be_bytes());
    req[42..44].copy_from_slice(&internal_port.to_be_bytes());
    req
}

/// Parse a PCP MAP response, validating version/opcode/result/nonce/proto/
/// internal port against the request. Returns (external IP, port, lifetime).
#[must_use]
pub fn parse_pcp_map_response(
    bytes: &[u8],
    nonce: &[u8; 12],
    proto: NatPmpProtocol,
    internal_port: u16,
) -> Option<(Ipv4Addr, u16, u32)> {
    let byte = |i: usize| bytes.get(i).copied();
    if byte(0) != Some(2) || byte(1) != Some(0x81) || byte(3) != Some(0) {
        return None;
    }
    if bytes.get(24..36) != Some(nonce.as_ref()) {
        return None;
    }
    let expected_proto = match proto {
        NatPmpProtocol::TCP => 6,
        NatPmpProtocol::UDP => 17,
    };
    if byte(36) != Some(expected_proto) {
        return None;
    }
    let be16 = |range: std::ops::Range<usize>| -> Option<u16> {
        Some(u16::from_be_bytes(bytes.get(range)?.try_into().ok()?))
    };
    let be32 = |range: std::ops::Range<usize>| -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(range)?.try_into().ok()?))
    };
    if be16(40..42)? != internal_port {
        return None;
    }
    Some((
        parse_ipv4_mapped(bytes.get(44..60)?)?,
        be16(42..44)?,
        be32(4..8)?,
    ))
}

fn ipv4_mapped(ip: Ipv4Addr) -> [u8; 16] {
    let mut out = [0_u8; 16];
    out[10] = 0xff;
    out[11] = 0xff;
    out[12..16].copy_from_slice(&ip.octets());
    out
}

fn parse_ipv4_mapped(bytes: &[u8]) -> Option<Ipv4Addr> {
    let prefix = bytes.get(..10)?;
    if bytes.len() != 16 || prefix.iter().any(|b| *b != 0) {
        return None;
    }
    if bytes.get(10) != Some(&0xff) || bytes.get(11) != Some(&0xff) {
        return None;
    }
    Some(Ipv4Addr::new(
        *bytes.get(12)?,
        *bytes.get(13)?,
        *bytes.get(14)?,
        *bytes.get(15)?,
    ))
}

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn fresh_nonce(port: u16) -> [u8; 12] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut state = u64::try_from(nanos).unwrap_or(0)
        ^ NONCE_COUNTER
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(port);
    let mut nonce = [0_u8; 12];
    for word in nonce.chunks_mut(8) {
        // splitmix64
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        for (dst, src) in word.iter_mut().zip(z.to_be_bytes()) {
            *dst = src;
        }
    }
    nonce
}

/// One PCP attempt for every target port (no NAT-PMP involved).
pub async fn pcp_attempt(addrs: &[Multiaddr]) -> (Vec<(String, String)>, Option<Duration>) {
    let targets = mapping_targets(addrs);
    if targets.is_empty() {
        return (Vec::new(), None);
    }
    let Ok(gateway) = natpmp::get_default_gateway() else {
        crate::net_diag::record_upnp_status("PCP fallback: no gateway");
        return (Vec::new(), None);
    };
    let Ok(socket) = tokio::net::UdpSocket::bind("0.0.0.0:0").await else {
        return (Vec::new(), None);
    };
    if socket.connect((gateway, 5350)).await.is_err() {
        return (Vec::new(), None);
    }
    let client_ip = match socket.local_addr() {
        Ok(std::net::SocketAddr::V4(v4)) => *v4.ip(),
        _ => return (Vec::new(), None),
    };
    let mut mapped = Vec::new();
    let mut lifetime = None;
    for (proto, port, local) in targets {
        let nonce = fresh_nonce(port);
        let request = pcp_map_request(MAPPING_LIFETIME_SECS, client_ip, proto, port, nonce);
        for _ in 0..3 {
            if socket.send(&request).await.is_err() {
                continue;
            }
            let mut buf = [0_u8; 60];
            let received =
                tokio::time::timeout(Duration::from_secs(2), socket.recv(&mut buf)).await;
            let Ok(Ok(len)) = received else { continue };
            if let Some((ip, ext_port, granted)) = buf
                .get(..len)
                .and_then(|received| parse_pcp_map_response(received, &nonce, proto, port))
            {
                if lifetime.is_none() {
                    lifetime = Some(Duration::from_secs(u64::from(granted)));
                }
                let external = external_multiaddr(ip, proto, ext_port);
                crate::net_diag::record_upnp_mapped(&local, &external.to_string());
                mapped.push((local.clone(), external.to_string()));
                break;
            }
        }
    }
    if mapped.is_empty() {
        crate::net_diag::record_upnp_status("PCP fallback failed");
    }
    (mapped, lifetime)
}

/// NAT-PMP first, PCP when NAT-PMP mapped nothing.
pub async fn attempt_any(addrs: &[Multiaddr]) -> (Vec<(String, String)>, Option<Duration>) {
    let (mapped, lifetime) = attempt(addrs).await;
    if !mapped.is_empty() {
        return (mapped, lifetime);
    }
    pcp_attempt(addrs).await
}

/// Spawn the renewal loop for `addrs`, superseding any previous loop.
pub fn spawn_renewal(addrs: Vec<Multiaddr>) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst).saturating_add(1);
    tokio::spawn(async move {
        loop {
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let (_, lifetime) = attempt_any(&addrs).await;
            let sleep = lifetime.map_or(RETRY_DELAY_SECS, |l| {
                (l.as_secs() / 2).clamp(MIN_RENEW_SECS, MAX_RENEW_SECS)
            });
            tokio::time::sleep(Duration::from_secs(sleep)).await;
        }
    });
}

/// Stop any running renewal loop (node stop).
pub fn stop() {
    fence(Ordering::SeqCst);
    GENERATION.fetch_add(1, Ordering::SeqCst);
}
