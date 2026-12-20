//! NAT-PMP (RFC 6886) port-mapping fallback when `UPnP` `IGD` is unavailable.
//!
//! The swarm's `UPnP` behaviour maps listen ports via `IGD`; on routers without
//! IGD it emits `GatewayNotFound`, and the swarm handler then runs this
//! module: for each listen port it requests a NAT-PMP mapping (TCP and/or
//! UDP, lifetime [`MAPPING_LIFETIME_SECS`]), records successes through the
//! same `net_diag` `UPnP` surfacing (`record_upnp_mapped`) the `IGD` path uses,
//! and returns the external multiaddrs so the caller can advertise + probe
//! them exactly like IGD-mapped addresses. A detached renewal loop re-arms
//! the mappings at half-life until [`stop`] bumps the generation (node stop
//! or a newer fallback attempt supersedes it).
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

/// Spawn the renewal loop for `addrs`, superseding any previous loop.
pub fn spawn_renewal(addrs: Vec<Multiaddr>) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst).saturating_add(1);
    tokio::spawn(async move {
        loop {
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let (_, lifetime) = attempt(&addrs).await;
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
