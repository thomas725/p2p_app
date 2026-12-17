//! Swarm event fan-out and mobile-side event processing.

use super::{CONNECTED_PEERS, p2plog_debug};
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{record_peer_received_name_change, save_peer};
use tokio::sync::mpsc;

/// Fan out swarm events to consumers, running each event's synchronous side
/// effects exactly once. Kept as a named function so the async/sync boundary is
/// explicit: the nickname greeting is sent with `send().await` here, never with
/// `blocking_send` (which panics inside this Tokio task).
pub(super) async fn forward_swarm_events(
    mut rx: mpsc::Receiver<SwarmEvent>,
    cmd_tx: mpsc::Sender<SwarmCommand>,
    broadcast_tx: tokio::sync::broadcast::Sender<SwarmEvent>,
) {
    while let Some(ev) = rx.recv().await {
        if let Some(greeting) = process_event_for_mobile(&ev)
            && cmd_tx.send(greeting).await.is_err()
        {
            p2plog_debug("Failed to queue nickname greeting (node stopping)".to_string());
            break;
        }
        let _ = broadcast_tx.send(ev);
    }
}

/// Perform the synchronous side effects for one swarm event (save peers, store
/// nicknames, persist receipts). Returns the nickname-greeting command to send
/// on a new connection; the caller owns *how* it is sent so this stays safe to
/// call from both sync FRB entry points and the async forwarder.
pub(super) fn process_event_for_mobile(ev: &SwarmEvent) -> Option<SwarmCommand> {
    match ev {
        SwarmEvent::PeerConnected(peer_id) => {
            // Track connected peers for broadcast attribution.
            if let Ok(mut set) = CONNECTED_PEERS.lock() {
                set.on_peer_connected(peer_id.clone());
                // Feed the peer-session history used for `get_network_size()`.
                let _ =
                    crate::peers::record_peer_session(i32::try_from(set.len()).unwrap_or(i32::MAX));
            }
            // Don't save or greet on raw connect: on public DHT this fires for
            // random IPFS/libp2p nodes. Confirmed p2p_app peers are saved and
            // greeted by the swarm identify handler instead.
            None
        }
        SwarmEvent::PeerDisconnected { peer_id, at } => {
            if let Ok(mut set) = CONNECTED_PEERS.lock() {
                set.on_peer_disconnected(peer_id, *at);
                // Feed the peer-session history used for `get_network_size()`.
                let _ =
                    crate::peers::record_peer_session(i32::try_from(set.len()).unwrap_or(i32::MAX));
            }
            None
        }
        SwarmEvent::Receipt {
            peer_id, ack_for, ..
        } => {
            // Persist the receipt like the TUI does, so delivery state survives
            // restart and the Broadcast column's "confirmed" counts are not lost.
            let at = crate::current_timestamp();
            let is_dm = match crate::messages::message_is_dm(ack_for) {
                Ok(Some(is_dm)) => is_dm,
                _ => false,
            };
            let kind = i32::from(is_dm);
            if let Err(e) = crate::messages::save_receipt(ack_for, peer_id, kind, at) {
                p2plog_debug(format!("Failed to save receipt: {e}"));
            }
            None
        }
        SwarmEvent::BroadcastMessage(m) | SwarmEvent::DirectMessage(m) => {
            // Store the sender's announced nickname
            if let Some(nick) = &m.nickname {
                let _ = record_peer_received_name_change(&m.peer_id, nick);
            }
            // Nickname-only DMs are fully handled here (nickname stored above)
            // and are filtered out of the event stream by `poll_event`
            // (`is_nickname_only_dm`) so they never reach Dart or the DB.
            None
        }
        SwarmEvent::GroupMessage(m) => {
            // Store the sender's announced nickname (the group message itself is
            // persisted by the swarm handler).
            if let Some(nick) = &m.nickname {
                let _ = record_peer_received_name_change(&m.peer_id, nick);
            }
            None
        }
        // Inbound attachment finished downloading (files lane §12). The blob is
        // content-addressed on disk, so there is nothing to persist here — the
        // Dart side surfaces it off the `file_received` event.
        //
        // Log it exactly as the TUI does so the Flutter/web Log tab shows the
        // same "file arrived" line the TUI binary shows.
        SwarmEvent::FileReceived {
            peer_id,
            file_id,
            name,
            path,
        } => {
            p2plog_debug(format!(
                "Received file {name} ({file_id}) from {peer_id} at {path}"
            ));
            None
        }
        SwarmEvent::PeerExpired { peer_id } => {
            // Mirrors the TUI's log line (mDNS's peer-expiry notice).
            p2plog_debug(format!("Peer expired: {peer_id}"));
            None
        }
        SwarmEvent::PeerDiscovered { peer_id, addresses } => {
            let addrs: Vec<String> = addresses.iter().map(ToString::to_string).collect();
            if let Err(e) = save_peer(peer_id, &addrs) {
                p2plog_debug(format!("Failed to save discovered peer: {e}"));
            }
            None
        }
        _ => None,
    }
}
