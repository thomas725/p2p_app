//! Canonical address selection for public `PeerId` lookup.
//!
//! Kademlia peer routing returns the `PeerInfo` entries closest to a key. Only
//! the entry for the exact target is useful for dialing: a `/p2p/...` suffix on
//! another peer must never be rewritten to the target, because that would claim
//! an identity the address owner did not announce.

use libp2p::{Multiaddr, PeerId, multiaddr::Protocol};
use std::collections::HashSet;

/// Upper bound on the dial candidates kept from one lookup. A peer announces a
/// handful of interfaces at most; capping keeps the frontend popup readable.
pub const MAX_LOOKUP_ADDRESSES: usize = 8;

/// Build canonical dial candidates for `target` from peer-routing entries.
///
/// Addresses without a peer suffix get the expected target appended. A suffix
/// naming a different peer is dropped, relay circuits are left intact, and
/// duplicates (including the same address with/without an explicit suffix) are
/// removed. The list is capped at [`MAX_LOOKUP_ADDRESSES`].
#[must_use]
pub fn dial_addresses_for_peer<I>(target: &PeerId, entries: I) -> Vec<String>
where
    I: IntoIterator<Item = (PeerId, Vec<Multiaddr>)>,
{
    let mut seen = HashSet::new();
    let mut addresses = Vec::new();
    for (peer, announced) in entries {
        if peer != *target {
            continue;
        }
        for addr in announced {
            let canonical = match addr.iter().last() {
                Some(Protocol::P2p(other)) if other != *target => continue,
                Some(Protocol::P2p(_)) => addr,
                _ => match addr.with_p2p(*target) {
                    Ok(canonical) => canonical,
                    Err(original) => original,
                },
            };
            let text = canonical.to_string();
            if seen.insert(text.clone()) {
                addresses.push(text);
            }
            if addresses.len() >= MAX_LOOKUP_ADDRESSES {
                return addresses;
            }
        }
    }
    addresses
}

/// True when a result belongs to the query that armed it.
///
/// A pasted ID may be echoed back in canonical form, so parse both sides when
/// possible and compare the `PeerId`s; fall back to exact text for inputs that
/// cannot be parsed (e.g. the "invalid peer ID" failure result).
#[must_use]
pub fn result_matches_query(query: &str, result_peer_id: &str) -> bool {
    if query == result_peer_id {
        return true;
    }
    match (query.parse::<PeerId>(), result_peer_id.parse::<PeerId>()) {
        (Ok(submitted), Ok(result)) => submitted == result,
        _ => false,
    }
}

/// Human-readable result line shared by the TUI popup and Flutter snackbar.
#[must_use]
pub fn result_notice(peer_id: &str, addresses: &[String], error: Option<&str>) -> String {
    if let Some(error) = error {
        return format!("Peer lookup failed for {peer_id}: {error}");
    }
    addresses.first().map_or_else(
        || format!("No usable addresses found for {peer_id}"),
        |address| {
            format!(
                "Found {peer_id} at {} address(es); dialing {address}",
                addresses.len()
            )
        },
    )
}

#[cfg(test)]
#[path = "../tests/unit/unit_peer_lookup.rs"]
mod tests;
