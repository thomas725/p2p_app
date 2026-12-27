//! Live diagnostics snapshot and reset.

use super::interfaces::cached_interfaces;
use super::relay::reachability_label;
use super::{LiveState, NetworkDetails, live_state, record_dht_routing_cache_hints};
use std::sync::PoisonError;

/// Return the live network diagnostics snapshot.
///
/// Enumerating OS interfaces is cached for five seconds (the private
/// `INTERFACE_CACHE_TTL_SECS`) so it can be called from a render loop.
#[must_use]
pub fn snapshot() -> NetworkDetails {
    let mut details = {
        let live = live_state().lock().unwrap_or_else(PoisonError::into_inner);
        NetworkDetails {
            interfaces: Vec::new(),
            listen_addrs: live.listen_addrs.clone(),
            external_addrs: live.external_addrs.clone(),
            external_candidates: live.external_candidates.clone(),
            reachability: reachability_label(&live),
            nat_status: live.nat_status.clone(),
            nat_public_addr: live.nat_public_addr.clone(),
            nat_probe_successes: live.nat_probe_successes,
            nat_probe_failures: live.nat_probe_failures,
            hole_punch_attempts: live.hole_punch_attempts,
            hole_punch_successes: live.hole_punch_successes,
            relay_reservations: live.relay_reservations.clone(),
            relay_status: live.relay_status.clone(),
            dht_mode: live.dht_mode.clone(),
            dht_connected: live.dht_connected,
            dht_routing_peers: live.dht_routing_peers,
            dht_bootstrap_successes: live.dht_bootstrap_successes,
            dht_bootstrap_failures: live.dht_bootstrap_failures,
            dht_routing_cache_hints: live.dht_routing_cache_hints,
            dht_status: String::new(),
            autonat_status: String::new(),
            hole_punch_status: String::new(),
            relay_summary: String::new(),
            dht_announcement_summary: String::new(),
            upnp_summary: String::new(),
            upnp_status: live.upnp_status.clone(),
            upnp_mappings: live.upnp_mappings.clone(),
            dht_announced: live.dht_announced,
            dht_announce_status: live.dht_announce_status.clone(),
            dht_announce_at: live.dht_announce_at,
            candidate_public_dht_ips: Vec::new(),
        }
    };
    details.interfaces = cached_interfaces();
    details.refresh_summaries();
    // DHT announcement details are Private-mode only; encode that decision
    // in the snapshot so frontends render a non-empty summary uniformly.
    if crate::settings::dht_mode() != crate::settings::DhtMode::Private {
        details.dht_announcement_summary.clear();
    }
    details
}

/// Clear the live state (node stop / test isolation). Interfaces keep their
/// cache (they are OS state, not node state).
pub fn reset() {
    *live_state().lock().unwrap_or_else(PoisonError::into_inner) = LiveState::default();
    // Preserve the persisted DHT routing-hint count (DB state, not node state).
    let count = crate::db::sqlite_connect()
        .ok()
        .and_then(|mut conn| crate::dht_routing_cache::count(&mut conn).ok())
        .and_then(|n| u32::try_from(n).ok());
    if let Some(value) = count {
        record_dht_routing_cache_hints(value);
    }
}

// --- Live state -------------------------------------------------------------
