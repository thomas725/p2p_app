//! DHT diagnostics recorders and announcement helpers.

use super::{ANNOUNCE_INTERVAL_SECS, live_state, with_live};
use std::sync::PoisonError;

/// Record Kademlia's mode and routing-table size.
pub fn record_dht_mode(mode: &str) {
    with_live(|live| {
        live.dht_mode = mode.to_string();
        live.dht_connected = mode == "Server" || live.dht_routing_peers > 0;
    });
}

/// Record the current DHT routing-table size.
pub fn record_dht_routing_peers(peers: u32) {
    with_live(|live| {
        live.dht_routing_peers = peers;
        live.dht_connected = live.dht_mode == "Server" || peers > 0;
    });
}

/// Record the number of cached public-DHT routing hints.
pub fn record_dht_routing_cache_hints(count: u32) {
    with_live(|live| live.dht_routing_cache_hints = count);
}

/// Record one bootstrap query outcome.
pub fn record_dht_bootstrap(success: bool) {
    with_live(|live| {
        if success {
            live.dht_bootstrap_successes = live.dht_bootstrap_successes.saturating_add(1);
        } else {
            live.dht_bootstrap_failures = live.dht_bootstrap_failures.saturating_add(1);
        }
    });
}

/// Whether an announcement should be attempted now (rate-limited).
#[must_use]
pub fn announce_due() -> bool {
    let now = crate::current_timestamp();
    let live = live_state().lock().unwrap_or_else(PoisonError::into_inner);
    live.last_announce_attempt
        .is_none_or(|last| now >= last + ANNOUNCE_INTERVAL_SECS)
}

/// Mark that an announcement is being attempted.
pub fn record_dht_announce_attempt() {
    with_live(|live| {
        live.last_announce_attempt = Some(crate::current_timestamp());
        live.dht_announce_status = "Announcing…".to_string();
    });
}

/// Record the outcome of the last announcement to the DHT.
pub fn record_dht_announce_result(ok: bool, message: &str) {
    with_live(|live| {
        live.dht_announced = ok;
        live.dht_announce_status = message.to_string();
        if ok {
            live.dht_announce_at = Some(crate::current_timestamp());
        }
    });
}

/// Serialize the DHT announcement payload for our peer record.
#[must_use]
pub fn announce_record_json(peer_id: &str, addresses: &[String], public: bool) -> Option<Vec<u8>> {
    serde_json::to_vec(&serde_json::json!({
        "peerId": peer_id,
        "addresses": addresses,
        "public": public,
    }))
    .ok()
}
