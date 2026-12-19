//! Discovery lane, split out of [`super`].
//!
//! Kademlia routing/lookup/announce handling and bootstrap-address
//! resolution. Policy (when public DHT is enabled, which addresses may be
//! announced) stays in [`crate::settings`]/[`crate::net_diag`]; this file
//! owns only the swarm-side glue.

use super::dispatch::dial_peer;
#[cfg(feature = "kad")]
use super::lookup_queries;
use crate::behavior::AppBehaviour;
use crate::p2plog_debug;
use crate::types::SwarmEvent;
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

#[cfg(not(feature = "kad"))]
pub(super) fn refresh_dht_routing(_swarm: &mut Swarm<AppBehaviour>) {}
/// Refresh the cached DHT routing-table size from Kademlia's k-buckets and
/// persist the currently connected entries as startup routing hints, so the
/// routing peers shown in Network details survive a restart (the startup
/// dial path already reloads `dht_routing_cache` via `dial_cached_dht_hints`).
#[cfg(feature = "kad")]
pub(super) fn refresh_dht_routing(swarm: &mut Swarm<AppBehaviour>) {
    let mut peers = 0_usize;
    let mut entries: Vec<(libp2p::PeerId, Vec<libp2p::Multiaddr>)> = Vec::new();
    for bucket in swarm.behaviour_mut().kad.kbuckets() {
        peers = peers.saturating_add(bucket.num_entries());
        for entry in bucket.iter() {
            if entry.status == libp2p::kad::NodeStatus::Connected {
                entries.push((
                    *entry.node.key.preimage(),
                    entry.node.value.iter().cloned().collect(),
                ));
            }
        }
    }
    crate::net_diag::record_dht_routing_peers(u32::try_from(peers).unwrap_or(u32::MAX));
    cache_dht_peer_hints(&entries);
}

/// Translate a Kademlia query result into the diagnostics snapshot and, for a
/// final `GetClosestPeers` result, into the app-level lookup event.
#[cfg(feature = "kad")]
pub(super) async fn handle_kad_query(
    id: libp2p::kad::QueryId,
    result: libp2p::kad::QueryResult,
    last: bool,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match result {
        libp2p::kad::QueryResult::Bootstrap(Ok(_)) => {
            crate::net_diag::record_dht_bootstrap(true);
        }
        libp2p::kad::QueryResult::Bootstrap(Err(e)) => {
            crate::net_diag::record_dht_bootstrap(false);
            p2plog_debug(format!(
                "DHT bootstrap query failed (bootstrap peers may be unreachable): {e}"
            ));
        }
        libp2p::kad::QueryResult::PutRecord(Ok(_)) => {
            crate::net_diag::record_dht_announce_result(true, "Announced to the DHT");
        }
        libp2p::kad::QueryResult::PutRecord(Err(e)) => {
            crate::net_diag::record_dht_announce_result(false, &format!("Announce failed: {e}"));
        }
        libp2p::kad::QueryResult::GetClosestPeers(Ok(ok)) => {
            finish_peer_lookup(id, Ok(ok.peers), last, event_tx, swarm).await;
        }
        libp2p::kad::QueryResult::GetClosestPeers(Err(e)) => {
            finish_peer_lookup(id, Err(e.to_string()), last, event_tx, swarm).await;
        }
        _ => {}
    }
}

#[cfg(feature = "kad")]
fn cache_dht_peer_hints(entries: &[(libp2p::PeerId, Vec<libp2p::Multiaddr>)]) {
    if !public_dht_effectively_enabled() {
        return;
    }
    let entries: Vec<(libp2p::PeerId, Vec<libp2p::Multiaddr>)> = entries
        .iter()
        .filter(|(peer_id, addrs)| {
            !addrs.is_empty() && !crate::blocklist::is_blocked(&peer_id.to_string())
        })
        .cloned()
        .collect();
    if entries.is_empty() {
        return;
    }
    let Ok(mut conn) = crate::db::sqlite_connect() else {
        return;
    };
    if let Err(e) = crate::dht_routing_cache::upsert_peers(&mut conn, &entries, "public_dht") {
        p2plog_debug(format!("Failed to cache DHT routing hints: {e}"));
    }
}

#[cfg(feature = "kad")]
async fn finish_peer_lookup(
    id: libp2p::kad::QueryId,
    result: Result<Vec<libp2p::kad::PeerInfo>, String>,
    last: bool,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    if !last {
        return;
    }
    let Some(target) = lookup_queries()
        .lock()
        .map_or(None, |mut queries| queries.remove(&id))
    else {
        return;
    };
    let Ok(peer) = target.parse::<libp2p::PeerId>() else {
        return;
    };
    let (addresses, error) = match result {
        Ok(peers) => {
            let entries = peers
                .into_iter()
                .map(|info| (info.peer_id, info.addrs))
                .collect::<Vec<_>>();
            cache_dht_peer_hints(&entries);
            let addresses = crate::peer_lookup::dial_addresses_for_peer(&peer, entries);
            if let Some(first) = addresses.first() {
                dial_peer(first, swarm);
                (addresses, None)
            } else {
                (addresses, Some("no usable addresses".to_string()))
            }
        }
        Err(error) => (Vec::new(), Some(error)),
    };
    let notice = crate::peer_lookup::result_notice(&target, &addresses, error.as_deref());
    let _ = event_tx
        .send(SwarmEvent::PeerLookupResult {
            peer_id: target,
            addresses,
            error,
        })
        .await;
    p2plog_debug(notice);
}

#[cfg(feature = "kad")]
pub(super) async fn start_peer_lookup(
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(target) = peer_id.parse::<libp2p::PeerId>() else {
        let _ = event_tx
            .send(SwarmEvent::PeerLookupResult {
                peer_id: peer_id.to_string(),
                addresses: Vec::new(),
                error: Some("invalid peer ID".to_string()),
            })
            .await;
        return;
    };
    let canonical = target.to_string();
    if crate::blocklist::is_blocked(&canonical) {
        let _ = event_tx
            .send(SwarmEvent::PeerLookupResult {
                peer_id: canonical,
                addresses: Vec::new(),
                error: Some("peer is blocked".to_string()),
            })
            .await;
        return;
    }
    let id = swarm.behaviour_mut().kad.get_closest_peers(target);
    if let Ok(mut queries) = lookup_queries().lock() {
        queries.insert(id, canonical);
    }
}

#[cfg(not(feature = "kad"))]
pub(super) async fn start_peer_lookup(
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    _swarm: &mut Swarm<AppBehaviour>,
) {
    let _ = event_tx
        .send(SwarmEvent::PeerLookupResult {
            peer_id: peer_id.to_string(),
            addresses: Vec::new(),
            error: Some("Kademlia peer routing is disabled".to_string()),
        })
        .await;
}

/// Publish our peer record to the DHT (rate-limited), so other nodes can find
/// and reach us. The record is keyed by our peer ID and carries the addresses
/// we believe are reachable (confirmed external addresses first).
#[cfg(not(feature = "kad"))]
pub(super) fn maybe_announce(_swarm: &mut Swarm<AppBehaviour>) {}

#[cfg(feature = "kad")]
pub(super) fn maybe_announce(_swarm: &mut Swarm<AppBehaviour>) {
    // LAN-only mode (US-051): never publish our record to the global DHT.
    if crate::settings::lan_only() {
        return;
    }
    if !crate::net_diag::announce_due() {
        return;
    }
    // Private DHT mode is reserved for a future private swarm where custom
    // records may be valid. Public IPFS/Amino DHT rejects /p2p-chat/peer/...
    // records, so do not spam put_record there; peer routing is used instead.
    crate::net_diag::record_dht_announce_attempt();
    let message = match crate::settings::dht_mode() {
        crate::settings::DhtMode::Private => {
            "Private DHT announcement not implemented yet (peer routing is used)"
        }
        _ => "Not published: public IPFS DHT rejects custom records (peer routing is used)",
    };
    crate::net_diag::record_dht_announce_result(false, message);
}

/// Public IPFS bootstrap nodes, used only when the operator opts in with
/// `P2P_PUBLIC_DHT` (or lists their own peers).
#[cfg(feature = "kad")]
const PUBLIC_BOOTSTRAP_PEERS: &str = concat!(
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmNnooDu7bfjPFoTZYxMNLWUQJyrVwtbZg5gBMjTezGAJN,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmQCU2EcMqAqQPR2i9bChDtGNJchTbq5TbXJJ16u19uLTa,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmbLHAnMoJPWSCR5Zhtx6BHJX9KiKNN6tpvbUcqanj75Nb,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmcZf59bWwK5XFi76CZX8cbJ4BhTzzA3gU1ZjYZcYW3dwt,"
);

/// Bootstrap multiaddrs to dial at node start.
///
/// Precedence, highest first:
///
/// 1. `P2P_BOOTSTRAP` — when the variable is **set** it wins outright, even
///    when empty (that is the documented way to disable bootstrapping and
///    ignore the persisted list).
/// 2. The persisted `network_peers` list of kind `bootstrap`, editable from
///    Settings in both frontends.
/// 3. The public IPFS bootstrap nodes, only when public discovery is opted in
///    — either `P2P_PUBLIC_DHT` or the persisted first-run/Settings choice.
///    A falsey `P2P_PUBLIC_DHT` overrides the persisted choice; an absent value
///    leaves it in control. A default install stays LAN-only (mDNS) and
///    generates no global DHT traffic.
#[cfg(not(feature = "kad"))]
pub(super) fn bootstrap_addrs() -> Vec<libp2p::Multiaddr> {
    Vec::new()
}

#[cfg(feature = "kad")]
pub(super) fn bootstrap_addrs() -> Vec<libp2p::Multiaddr> {
    // LAN-only mode (US-051): no internet bootstrap, regardless of env or
    // persisted entries. mDNS and manual direct dials still work.
    if crate::settings::lan_only() {
        return Vec::new();
    }
    if let Ok(value) = std::env::var("P2P_BOOTSTRAP") {
        return parse_bootstrap_addrs(&value);
    }
    let stored = crate::network_config::stored_bootstrap_addrs();
    if !stored.is_empty() {
        return stored;
    }
    let public_enabled = crate::settings::public_dht_env_override()
        .unwrap_or_else(crate::settings::public_dht_enabled);
    if public_enabled {
        return parse_bootstrap_addrs(PUBLIC_BOOTSTRAP_PEERS);
    }
    Vec::new()
}

#[cfg(feature = "kad")]
pub(super) fn public_dht_effectively_enabled() -> bool {
    if crate::settings::lan_only() {
        return false;
    }
    crate::settings::public_dht_env_override().unwrap_or_else(crate::settings::public_dht_enabled)
}

#[cfg(feature = "kad")]
pub(super) fn dial_cached_dht_hints(swarm: &mut Swarm<AppBehaviour>) {
    let Ok(mut conn) = crate::db::sqlite_connect() else {
        return;
    };
    let hints = match crate::dht_routing_cache::load_startup_hints(
        &mut conn,
        crate::dht_routing_cache::DEFAULT_HINT_LIMIT,
    ) {
        Ok(hints) => {
            crate::dht_routing_cache::refresh_net_diag_count(&mut conn);
            hints
        }
        Err(e) => {
            crate::dht_routing_cache::refresh_net_diag_count(&mut conn);
            p2plog_debug(format!("Failed to load DHT routing cache: {e}"));
            return;
        }
    };
    let local_peer = *swarm.local_peer_id();
    let mut dialed = 0_usize;
    for hint in hints {
        let Ok(peer_id) = hint.peer_id.parse::<libp2p::PeerId>() else {
            continue;
        };
        if peer_id == local_peer || crate::blocklist::is_blocked(&peer_id.to_string()) {
            continue;
        }
        for addr in hint.addresses {
            let Ok(mut ma) = addr.parse::<libp2p::Multiaddr>() else {
                continue;
            };
            if !addr.ends_with(&format!("/p2p/{peer_id}")) {
                ma.push(libp2p::multiaddr::Protocol::P2p(peer_id));
            }
            if swarm.dial(ma.clone()).is_ok() {
                dialed = dialed.saturating_add(1);
            }
            swarm.behaviour_mut().kad.add_address(&peer_id, ma);
        }
    }
    if dialed > 0 {
        p2plog_debug(format!(
            "Dialed {dialed} cached DHT routing hint address(es)"
        ));
    }
}

/// Parse a comma-separated bootstrap list, dropping entries that do not parse.
#[cfg(feature = "kad")]
pub(super) fn parse_bootstrap_addrs(list: &str) -> Vec<libp2p::Multiaddr> {
    let mut addrs: Vec<libp2p::Multiaddr> = Vec::new();
    for addr in list.split(',') {
        let addr = addr.trim();
        if addr.is_empty() {
            continue;
        }
        if let Ok(ma) = addr.parse::<libp2p::Multiaddr>() {
            if !addrs.contains(&ma) {
                addrs.push(ma);
            }
        } else {
            p2plog_debug(format!("Invalid bootstrap multiaddr: {addr}"));
        }
    }
    addrs
}

/// Apply the persisted DHT/discovery mode to a running swarm (best-effort).
#[cfg(feature = "kad")]
pub(super) fn apply_dht_mode(swarm: &mut Swarm<AppBehaviour>) {
    match crate::settings::dht_mode() {
        crate::settings::DhtMode::Off => {
            crate::net_diag::record_dht_mode("Off");
            p2plog_debug("DHT mode applied: off (no public bootstrap/announce)".to_string());
        }
        crate::settings::DhtMode::Private => {
            crate::net_diag::record_dht_mode("Client");
            p2plog_debug(
                "DHT mode applied: private (reserved; peer routing/announce unchanged)".to_string(),
            );
        }
        crate::settings::DhtMode::Public => {
            crate::net_diag::record_dht_mode("Client");
            let addrs = bootstrap_addrs();
            if addrs.is_empty() {
                p2plog_debug(
                    "DHT mode applied: public, but no bootstrap peers configured".to_string(),
                );
            } else {
                p2plog_debug(format!(
                    "DHT mode applied: public, dialing {} bootstrap peer(s)",
                    addrs.len()
                ));
                for addr in addrs {
                    if let Err(e) = swarm.dial(addr.clone()) {
                        p2plog_debug(format!("Failed to dial bootstrap peer {addr}: {e}"));
                    }
                }
            }
            if public_dht_effectively_enabled() {
                dial_cached_dht_hints(swarm);
            }
        }
    }
}

/// Apply the persisted DHT/discovery mode to a running swarm (best-effort).
#[cfg(not(feature = "kad"))]
pub(super) fn apply_dht_mode(_swarm: &mut Swarm<AppBehaviour>) {}
