//! Connection lifecycle, split out of [`super`].
//!
//! Established/closed connection handling, listen/external address
//! announcements, and per-peer ping quality recording. Swarm dispatch and
//! relay state stay in the parent module.

use super::dispatch::{handle_incoming_connection_error, handle_outgoing_connection_error};
use super::{RelayState, peer_is_blocked, retry_outbox_rows};
use crate::behavior::AppBehaviour;
use crate::behavior::AppBehaviourEvent as AppEv;
#[cfg(feature = "kad")]
use crate::file_transfer::abandon_transfers_from;
use crate::p2plog_debug;
use crate::swarm_handler::discovery::{bootstrap_addrs, maybe_announce, refresh_dht_routing};
use crate::types::SwarmEvent;
use libp2p::swarm::{Swarm, SwarmEvent as Libp2pSwarmEvent};
use std::collections::HashMap;
use tokio::sync::mpsc;

/// `PeerConnected` is sent, but libp2p still emits its `ConnectionClosed`. Without
/// this tracker that close would emit an unmatched `PeerDisconnected`, decrementing
/// the frontends' connection count (and recording a phantom session sample) for a
/// peer that was never counted. The count handles libp2p's multiple connections
/// to one peer: every announced connect is balanced by exactly one disconnect.
#[derive(Default)]
pub(super) struct AnnouncedConnections(HashMap<String, usize>);

impl AnnouncedConnections {
    /// Record a connection that is about to be announced as `PeerConnected`.
    pub(super) fn on_connected(&mut self, peer_id: &str) {
        let count = self.0.entry(peer_id.to_string()).or_default();
        *count = count.saturating_add(1);
    }

    /// Whether this peer has already been announced as connected.
    pub(super) fn is_announced(&self, peer_id: &str) -> bool {
        self.0.contains_key(peer_id)
    }

    /// Record a closed connection. Returns `true` only when a matching
    /// `PeerConnected` was previously announced, so the caller may emit a
    /// `PeerDisconnected` event.
    pub(super) fn on_disconnected(&mut self, peer_id: &str) -> bool {
        match self.0.get_mut(peer_id) {
            Some(count) if *count > 1 => {
                *count = count.saturating_sub(1);
                true
            }
            Some(_) => {
                self.0.remove(peer_id);
                true
            }
            None => false,
        }
    }
}

pub(super) async fn handle_connection_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    relays: &mut RelayState,
    announced: &mut AnnouncedConnections,
) {
    match swarm_event {
        Libp2pSwarmEvent::ConnectionEstablished { peer_id, .. } => {
            let peer_id_str = peer_id.to_string();
            handle_connection_established(peer_id, event_tx, swarm, relays, announced).await;
            if let Ok(mut conn) = crate::db::sqlite_connect() {
                let _ = crate::dht_routing_cache::mark_success(&mut conn, &peer_id);
            }
            // Store-and-forward: retry any sealed DMs addressed to this peer
            // that were parked while it was offline.
            match crate::dm_outbox::pending_for(&peer_id_str) {
                Ok(rows) => retry_outbox_rows(rows, swarm),
                Err(e) => {
                    p2plog_debug(format!("Failed to load pending DMs on reconnect: {e}"));
                }
            }
        }
        Libp2pSwarmEvent::ConnectionClosed { peer_id, .. } => {
            handle_connection_closed(peer_id, event_tx, swarm, announced).await;
        }
        Libp2pSwarmEvent::NewListenAddr { address, .. } => {
            handle_new_listen_addr(address, event_tx).await;
        }
        Libp2pSwarmEvent::NewExternalAddrCandidate { address } => {
            crate::net_diag::record_external_candidate(&address.to_string());
        }
        Libp2pSwarmEvent::ExternalAddrConfirmed { address } => {
            handle_external_addr_confirmed(address, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::ExternalAddrExpired { address } => {
            crate::net_diag::expire_external_addr(&address.to_string());
        }
        Libp2pSwarmEvent::ListenerClosed {
            listener_id,
            reason,
            ..
        } => {
            let reason = reason.map_or_else(|e| e.to_string(), |()| "closed".to_string());
            relays.on_listener_closed(listener_id, &reason);
        }
        Libp2pSwarmEvent::ListenerError { listener_id, error } => {
            relays.on_listener_closed(listener_id, &error.to_string());
        }
        Libp2pSwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
            handle_outgoing_connection_error(peer_id, &error);
        }
        Libp2pSwarmEvent::IncomingConnectionError {
            send_back_addr,
            error,
            ..
        } => {
            handle_incoming_connection_error(&send_back_addr, &error);
        }
        _ => {}
    }
}

async fn handle_connection_established(
    peer_id: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    relays: &mut RelayState,
    announced: &mut AnnouncedConnections,
) {
    // Blocklist (US-054): refuse the connection instead of tracking it. The
    // peer can still resolve us via mDNS/DHT, so dropping the inbound dial is
    // the only way to keep it from meshing with us. Never announce it as
    // connected — otherwise its close emits an unmatched disconnect.
    if peer_is_blocked(&peer_id) {
        p2plog_debug(format!("Disconnecting blocked peer {peer_id}"));
        let _ = swarm.disconnect_peer_id(peer_id);
        return;
    }
    let peer_str = peer_id.to_string();
    // Only announce known app peers as "connected" immediately. Unknown peers
    // (common on the public DHT) are deferred until Identify confirms they
    // advertise /p2p-chat/; otherwise random IPFS nodes inflate connected-peer
    // counts, peer-session stats and gossipsub churn.
    if crate::peers::peer_exists(&peer_str) {
        announced.on_connected(&peer_str);
        let _ = event_tx
            .send(SwarmEvent::PeerConnected(peer_str.clone()))
            .await;
    } else {
        p2plog_debug(format!(
            "Connected to unknown peer {peer_str}; deferring announcement until identify"
        ));
    }
    #[cfg(feature = "kad")]
    if !crate::settings::lan_only() && !bootstrap_addrs().is_empty() {
        match swarm.behaviour_mut().kad.bootstrap() {
            Ok(_) => {}
            Err(e) => {
                p2plog_debug(format!(
                    "DHT bootstrap could not start (no known peers/addresses yet): {e}"
                ));
            }
        }
        refresh_dht_routing(swarm);
    }
    relays.request_reservation(peer_id, swarm);
    #[cfg(feature = "kad")]
    maybe_announce(swarm);
}

async fn handle_connection_closed(
    peer_id: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
) {
    // Only a peer we actually announced as connected may emit a disconnect.
    // A blocked peer is disconnected before `PeerConnected`, so its close must
    // not decrement the frontends' counts or record a phantom session sample.
    if announced.on_disconnected(&peer_id.to_string()) {
        let _ = event_tx
            .send(SwarmEvent::PeerDisconnected {
                peer_id: peer_id.to_string(),
                at: crate::current_timestamp(),
            })
            .await;
    }
    // Once the peer's last connection is gone it can no longer serve any pull
    // it started: drop its stale ping samples and abandon its in-flight file
    // transfers so they neither wedge future fetches nor block blob GC.
    if !swarm.is_connected(&peer_id) {
        let peer_id_str = peer_id.to_string();
        crate::net_diag::clear_peer_quality(&peer_id_str);
        abandon_transfers_from(&peer_id_str);
        crate::shares::abandon_pending_from(&peer_id_str);
    }
    #[cfg(feature = "kad")]
    refresh_dht_routing(swarm);
}

/// Feed one ping outcome into the per-peer connection-quality sample.
pub(super) fn record_ping(
    peer: libp2p::PeerId,
    result: &Result<std::time::Duration, libp2p::ping::Failure>,
) {
    match result {
        Ok(rtt) => {
            crate::net_diag::record_ping_rtt(&peer.to_string(), rtt.as_secs_f64() * 1000.0);
        }
        Err(_) => crate::net_diag::record_ping_failure(&peer.to_string()),
    }
}

pub(super) async fn handle_new_listen_addr(
    address: libp2p::Multiaddr,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    crate::net_diag::record_listen_addr(&address.to_string());
    let _ = event_tx
        .send(SwarmEvent::ListenAddrEstablished(address.to_string()))
        .await;
}

pub(super) async fn handle_external_addr_confirmed(
    address: libp2p::Multiaddr,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    crate::net_diag::record_external_addr(&address.to_string());
    let _ = event_tx
        .send(SwarmEvent::ExternalAddressAdded(address.to_string()))
        .await;
    #[cfg(feature = "kad")]
    maybe_announce(swarm);
    #[cfg(not(feature = "kad"))]
    let _ = swarm;
}
