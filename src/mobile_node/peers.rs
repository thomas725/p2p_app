//! Peer lookup/dial helpers for the mobile node.

use super::{blocking_send_cmd, p2plog_debug, try_send_cmd};
use crate::types::SwarmCommand;
use chrono::TimeZone as _;
use serde::Serialize;

/// A known peer with the nickname fields needed by the mobile Peer Info page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobilePeerRecord {
    /// Stable libp2p peer ID.
    pub peer_id: String,
    /// First contact, formatted for display.
    pub first_seen: String,
    /// Last activity, formatted for display.
    pub last_seen: String,
    /// Nickname received from the peer, if any.
    pub nickname: Option<String>,
    /// Nickname assigned locally to this peer, if any.
    pub local_nickname: Option<String>,
    /// Resolved display name (local → received → generated petname).
    pub display_name: String,
}

/// Get all known peers from the database with nickname info.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_known_peers() -> Result<Vec<MobilePeerRecord>, String> {
    let known = crate::load_peers().map_err(|e| e.to_string())?;
    Ok(known
        .into_iter()
        .map(|p| {
            let display_name = crate::get_peer_display_name_or_short(&p.peer_id);
            MobilePeerRecord {
                peer_id: p.peer_id,
                first_seen: chrono::Utc
                    .from_utc_datetime(&p.first_seen)
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string(),
                last_seen: chrono::Utc
                    .from_utc_datetime(&p.last_seen)
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string(),
                nickname: p.received_nickname,
                local_nickname: p.peer_local_nickname,
                display_name,
            }
        })
        .collect())
}

// --- Message history types ---

/// Dial a peer by multiaddr (manual peer address entry, US-053).
///
/// # Errors
/// Returns an error if the address is invalid or the node is not running.
#[flutter_rust_bridge::frb(ignore)]
pub fn dial_peer(address: String) -> Result<(), String> {
    if !blocking_send_cmd(SwarmCommand::Dial { address }) {
        return Err("Failed to queue dial: node not running".into());
    }
    Ok(())
}

/// Look up a peer through the public DHT by its canonical `PeerId`.
///
/// The result arrives as a `peer_lookup_result` event; the first usable address
/// is dialed by the swarm. No contact is persisted by this call.
///
/// # Errors
/// Returns an error for an invalid/blocklisted ID or when the node is not
/// running.
#[flutter_rust_bridge::frb(ignore)]
pub fn lookup_peer(peer_id: String) -> Result<(), String> {
    let target = peer_id
        .parse::<libp2p::PeerId>()
        .map_err(|e| format!("invalid peer ID: {e}"))?;
    let canonical = target.to_string();
    if crate::blocklist::is_blocked(&canonical) {
        return Err("peer is blocked".to_string());
    }
    if !blocking_send_cmd(SwarmCommand::LookupPeer { peer_id: canonical }) {
        return Err("Failed to queue peer lookup: node not running".into());
    }
    Ok(())
}

/// Drop the live connection to a peer (blocklist toggle, US-054).
///
/// Best-effort: when the node is not running there is nothing to disconnect.
/// `try_send` keeps this callable from the sync FRB surface.
#[flutter_rust_bridge::frb(ignore)]
pub fn disconnect_peer(peer_id: &str) {
    if !try_send_cmd(SwarmCommand::DisconnectPeer {
        peer_id: peer_id.to_string(),
    }) {
        p2plog_debug(format!(
            "Failed to queue DisconnectPeer for {peer_id} (node not running)"
        ));
    }
}
