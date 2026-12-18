//! Relay reservation recorders and reachability/address helpers.

use super::{LiveState, push_unique, with_live};

/// Record a relay reservation accepted by a relay peer.
pub fn record_relay_reservation(relay_peer_id: &str) {
    with_live(|live| {
        push_unique(&mut live.relay_reservations, relay_peer_id);
        live.relay_status = format!("Reserved via {relay_peer_id}");
    });
}

/// Drop a relay reservation that is no longer held (its listener closed).
pub fn expire_relay_reservation(relay_peer_id: &str) {
    with_live(|live| {
        live.relay_reservations.retain(|id| id != relay_peer_id);
        if live.relay_reservations.is_empty() {
            live.relay_status = "No relay reservation".to_string();
        }
    });
}

/// Record a relay status line (failures, renewals, circuit establishment).
pub fn record_relay_status(status: &str) {
    with_live(|live| live.relay_status = status.to_string());
}

pub(super) fn reachability_label(live: &LiveState) -> String {
    if live.nat_status == "Public" {
        return "Public (directly reachable)".to_string();
    }
    if !live.relay_reservations.is_empty() {
        return "Relayed (reachable via a relay)".to_string();
    }
    if !live.external_addrs.is_empty() {
        return "External address known".to_string();
    }
    if live.nat_status == "Private" {
        return "Private (behind NAT)".to_string();
    }
    "Unknown".to_string()
}

/// Whether a multiaddr string points at a loopback address.
#[must_use]
pub fn is_loopback_addr(addr: &str) -> bool {
    addr.starts_with("/ip4/127.")
        || addr.starts_with("/ip6/::1")
        || addr.starts_with("/ip6/0:0:0:0:0:0:0:1")
}

/// Whether a multiaddr's `ip4`/`ip6` component matches `ip` exactly.
///
/// Comparing whole components (rather than substring matching) keeps a port or
/// peer ID from accidentally matching an allowed address.
#[must_use]
pub(super) fn address_has_ip(addr: &str, ip: &str) -> bool {
    let mut parts = addr.split('/').skip(1);
    while let Some(protocol) = parts.next() {
        let Some(value) = parts.next() else {
            break;
        };
        if matches!(protocol, "ip4" | "ip6") && value == ip {
            return true;
        }
    }
    false
}
