//! Shared tracking of currently connected peers.
//!
//! Both the TUI (`AppState`) and the Flutter backend (`mobile_node`) drive the
//! same [`ConnectedTracker`] from the `PeerConnected`/`PeerDisconnected` swarm
//! events, so every frontend reports the same set of peers that are *currently*
//! connected (plus the most recent disconnection) instead of inventing its own
//! bookkeeping.

use std::collections::HashSet;
use std::hash::BuildHasher;

/// Display-ready description of the most recent connection, shared by both
/// frontends.
///
/// Rust resolves the label through the canonical nickname/petname lookup and
/// formats the timestamp locally, so a peer that has since left the roster is
/// still named correctly and the TUI and Flutter rows read the same. The
/// `peer_id` is kept for click-through and stable identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastConnection {
    /// Peer ID of the last connected peer (or, after a restart, last seen).
    pub peer_id: String,
    /// Canonical display name for that peer.
    pub label: String,
    /// Local `YYYY-MM-DD HH:MM:SS` timestamp.
    pub timestamp: String,
    /// Canonical "timestamp · label" value for UI rows.
    pub display: String,
}

impl LastConnection {
    /// Build from a peer ID and an already-formatted timestamp string.
    ///
    /// Uses a non-creating name lookup so rendering a disconnect event for a
    /// random public-DHT peer never inserts a contact row.
    #[must_use]
    pub fn new(peer_id: &str, timestamp: String) -> Self {
        let label = crate::nickname::get_peer_display_name_or_short(peer_id);
        let display = if timestamp.is_empty() {
            label.clone()
        } else {
            format!("{timestamp} · {label}")
        };
        Self {
            peer_id: peer_id.to_string(),
            label,
            timestamp,
            display,
        }
    }

    /// Build from an in-session disconnection time (epoch seconds).
    #[must_use]
    pub fn from_epoch(peer_id: &str, at: f64) -> Self {
        Self::new(peer_id, crate::fmt::format_epoch_seconds(at))
    }
}

/// Currently connected peers in deterministic peer-ID order.
///
/// Every frontend-facing list that lets a user choose a peer uses this order,
/// so insertion into the hash set cannot change which row a key or click hits.
#[must_use]
pub fn sorted_connected_peer_ids<S: BuildHasher>(connected: &HashSet<String, S>) -> Vec<String> {
    let mut ids: Vec<String> = connected.iter().cloned().collect();
    ids.sort();
    ids
}

/// Pick the preferred peer when it is still connected, otherwise the first
/// connected peer (callers should pass canonical order). Returns `None` when
/// no peers are connected.
#[must_use]
pub fn select_preferred_peer<'a>(
    connected: &'a [String],
    preferred: Option<&str>,
) -> Option<&'a str> {
    if let Some(pref) = preferred {
        if let Some(found) = connected.iter().find(|id| id.as_str() == pref) {
            return Some(found.as_str());
        }
    }
    connected.first().map(String::as_str)
}

/// Tracks which peers are currently connected and, on disconnect, remembers the
/// most recent disconnection so frontends can show `last connected to <peer>`.
///
/// A single instance must only be mutated from the task that processes swarm
/// events (the TUI's command processor, or `mobile_node`'s event poller).
#[derive(Debug, Default, Clone)]
pub struct ConnectedTracker {
    connected: HashSet<String>,
    last_peer: Option<String>,
    last_time: Option<f64>,
}

impl ConnectedTracker {
    /// Create an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that `peer_id` just connected.
    pub fn on_peer_connected(&mut self, peer_id: String) {
        self.connected.insert(peer_id);
    }

    /// Record that `peer_id` just disconnected at `at` (epoch seconds).
    pub fn on_peer_disconnected(&mut self, peer_id: &str, at: f64) {
        self.connected.remove(peer_id);
        self.last_peer = Some(peer_id.to_string());
        self.last_time = Some(at);
    }

    /// Number of peers currently connected.
    #[must_use]
    pub fn len(&self) -> usize {
        self.connected.len()
    }

    /// Whether no peer is currently connected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.connected.is_empty()
    }

    /// Iterate over the IDs of the currently connected peers (`HashSet` order).
    pub fn connected_peer_ids(&self) -> impl Iterator<Item = &str> {
        self.connected.iter().map(String::as_str)
    }

    /// Currently connected peers in deterministic peer-ID order.
    #[must_use]
    pub fn sorted_connected_peer_ids(&self) -> Vec<String> {
        sorted_connected_peer_ids(&self.connected)
    }

    /// The most recent disconnection as `(peer_id, epoch_seconds)`, if any.
    #[must_use]
    pub const fn last_disconnection(&self) -> Option<(&str, f64)> {
        match (&self.last_peer, self.last_time) {
            (Some(peer), Some(at)) => Some((peer.as_str(), at)),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/unit_connected.rs"]
mod tests;
