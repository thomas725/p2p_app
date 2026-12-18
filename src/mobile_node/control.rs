//! Node control and event polling.

use super::SwarmEventJson;
use super::{CONNECTED_PEERS, NODE, event_to_json, lock_node_mutex};
use crate::types::{SwarmCommand, SwarmEvent};
use tokio::sync::mpsc;

/// Most recent disconnection observed in this mobile-node session, as owned
/// values (the tracker sits behind a mutex).
///
/// Used by the canonical last-connection resolver so Flutter survives a
/// restart with the DB-backed fallback instead of showing "Never".
#[flutter_rust_bridge::frb(ignore)]
#[must_use]
pub fn last_disconnection() -> Option<(String, f64)> {
    CONNECTED_PEERS.lock().ok().and_then(|tracker| {
        tracker
            .last_disconnection()
            .map(|(peer, at)| (peer.to_string(), at))
    })
}

/// Poll the next swarm event (non-blocking). Returns None if no event ready.
/// Also processes events: saves peers, sends nickname DMs, stores received nicknames.
#[flutter_rust_bridge::frb(ignore)]
pub fn poll_event() -> Result<Option<SwarmEventJson>, String> {
    let m = NODE.get().ok_or("Node not started")?;
    loop {
        let recv_result = {
            let mut node = lock_node_mutex(m);
            let mut rx = node.poll_receiver.take().ok_or("Node stopped")?;
            let r = rx.try_recv();
            node.poll_receiver = Some(rx);
            drop(node);
            r
        };
        let ev = match recv_result {
            Ok(ev) => ev,
            Err(tokio::sync::broadcast::error::TryRecvError::Empty) => return Ok(None),
            Err(tokio::sync::broadcast::error::TryRecvError::Closed) => {
                return Err("Swarm task ended".into());
            }
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                // Dropped some events under backpressure; keep going.
                continue;
            }
        };

        // Side effects already ran in the forwarder task.
        // Nickname-only broadcast/DM/group messages are name-exchange side
        // channels, not chat: skip them so they never reach Dart/web.
        if ev.is_nickname_only() {
            continue;
        }
        return Ok(Some(event_to_json(ev)));
    }
}

/// Subscribe to the node's event broadcast. Multiple frontends can subscribe
/// and each receives every event (fan-out). Side effects have already run in
/// the forwarder task.
#[flutter_rust_bridge::frb(ignore)]
pub fn subscribe_events() -> Result<tokio::sync::broadcast::Receiver<SwarmEvent>, String> {
    let m = NODE.get().ok_or("Node not started")?;
    let node = lock_node_mutex(m);
    node.event_broadcast
        .as_ref()
        .ok_or_else(|| "Node stopped".to_string())
        .map(tokio::sync::broadcast::Sender::subscribe)
}

/// Clone of the node's command sender (for frontends that drive the node).
#[flutter_rust_bridge::frb(ignore)]
pub fn command_sender() -> Result<mpsc::Sender<SwarmCommand>, String> {
    let m = NODE.get().ok_or("Node not started")?;
    let node = lock_node_mutex(m);
    node.cmd_tx
        .clone()
        .ok_or_else(|| "Node stopped".to_string())
}
