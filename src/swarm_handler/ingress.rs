//! Broadcast/Identify ingress, split out of [`super`].
//!
//! Decoded broadcast dispatch (signed-publisher attribution, attachment
//! pull, receipts) and Identify-based peer confirmation.

use super::connection::AnnouncedConnections;
use super::dm::make_ack_dm;
use crate::behavior::{AppBehaviour, BroadcastMessage};
use crate::file_transfer::maybe_start_fetch;
use crate::p2plog_debug;
use crate::types::SwarmEvent;
use libp2p::swarm::Swarm;
use std::time::SystemTime;
use tokio::sync::mpsc;

/// Dispatch a decoded broadcast: surface it as an event attributed to the
/// signed publisher, pull its attachment from the relay that forwarded it
/// (files lane §12), and send a best-effort receipt confirmation to the
/// publisher so it can confirm the right `broadcast_recipients` row.
pub(super) async fn handle_broadcast_message(
    bcast: BroadcastMessage,
    author: libp2p::PeerId,
    relay: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let latency = Some(crate::format_latency(bcast.sent_at, SystemTime::now()));

    let _ = event_tx
        .send(SwarmEvent::BroadcastMessage(crate::MessageEvent {
            content: bcast.content,
            peer_id: author.to_string(),
            latency,
            nickname: bcast.nickname.clone(),
            msg_id: bcast.msg_id.clone(),
            attachment: bcast.attachment.clone(),
            encrypted: false,
            reply_to: bcast.reply_to.clone(),
        }))
        .await;

    // Attachments are pulled from the relay — the last hop that re-sent the
    // message keeps the blob on disk to serve the chunk requests.
    if let Some(attachment) = bcast.attachment.as_ref() {
        maybe_start_fetch(&relay, attachment, swarm);
    }

    // Best-effort receipt confirmation for broadcasts: send a receipt-only
    // DM to the publisher, whose `broadcast_recipients` row can then be
    // confirmed. A relay never recorded that row, so acking it would be lost.
    if let Some(ack_for) = bcast.msg_id.clone() {
        let receipt = make_ack_dm(String::new(), Some(ack_for));
        swarm
            .behaviour_mut()
            .request_response
            .send_request(&author, receipt);
    }
}

#[cfg(feature = "kad")]
fn is_p2p_app_peer(info: &libp2p::identify::Info) -> bool {
    info.protocols
        .iter()
        .any(|p| p.as_ref().starts_with("/p2p-chat/"))
}

/// Filter out addresses for transports this build does not support, to avoid
/// noisy failed dials and useless address propagation.
fn is_supported_dial_addr(addr: &libp2p::Multiaddr) -> bool {
    let s = addr.to_string();
    if s.contains("/webtransport")
        || s.contains("/webrtc")
        || s.contains("/ws/")
        || s.ends_with("/ws")
        || s.contains("/wss/")
        || s.ends_with("/wss")
    {
        return false;
    }
    addr.iter().any(|p| {
        matches!(
            p,
            libp2p::multiaddr::Protocol::Tcp(_)
                | libp2p::multiaddr::Protocol::Udp(_)
                | libp2p::multiaddr::Protocol::Dns(_)
                | libp2p::multiaddr::Protocol::Dns4(_)
                | libp2p::multiaddr::Protocol::Dns6(_)
                | libp2p::multiaddr::Protocol::Dnsaddr(_)
                | libp2p::multiaddr::Protocol::P2pCircuit
        )
    })
}

#[cfg(feature = "kad")]
pub(super) async fn handle_identify_received(
    peer_id: libp2p::PeerId,
    info: &libp2p::identify::Info,
    swarm: &mut Swarm<AppBehaviour>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    announced: &mut AnnouncedConnections,
) {
    for addr in info
        .listen_addrs
        .iter()
        .filter(|a| is_supported_dial_addr(a))
    {
        swarm
            .behaviour_mut()
            .kad
            .add_address(&peer_id, addr.clone());
    }
    if !is_p2p_app_peer(info) {
        return;
    }
    let peer_str = peer_id.to_string();
    let addrs: Vec<String> = info
        .listen_addrs
        .iter()
        .filter(|a| is_supported_dial_addr(a))
        .map(ToString::to_string)
        .collect();
    if let Err(e) = crate::save_peer(&peer_str, &addrs) {
        p2plog_debug(format!("Failed to save peer on identify: {e}"));
    }
    swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer_id);

    // Unknown peers (public DHT) are not announced at connect time; announce
    // them now that Identify confirms they speak /p2p-chat/. max_established_per_peer=1
    // keeps the single-connection assumption safe.
    if !announced.is_announced(&peer_str) && swarm.is_connected(&peer_id) {
        announced.on_connected(&peer_str);
        let _ = event_tx
            .send(SwarmEvent::PeerConnected(peer_str.clone()))
            .await;
    }

    // Expose confirmed p2p_app peers to the frontends (they no longer save on
    // PeerConnected, so random public-DHT nodes don't become contacts).
    let _ = event_tx
        .send(SwarmEvent::PeerDiscovered {
            peer_id: peer_id.to_string(),
            addresses: info.listen_addrs.clone(),
        })
        .await;

    // Send our nickname to confirmed app peers (nickname exchange). This used
    // to happen on PeerConnected in the frontends, which leaked greetings to
    // random DHT peers. The greeting carries no `msg_id` on purpose: an ack
    // would otherwise surface as a phantom `Receipt` on the sender for an id
    // that never belonged to a stored message (and greetings are never queued
    // in the outbox, so nothing needs an ack to be cleared).
    let nickname = crate::nickname::get_self_nickname().ok().flatten();
    let dm = crate::behavior::DirectMessage {
        content: String::new(),
        timestamp: chrono::Utc::now().timestamp(),
        sent_at: None,
        nickname,
        msg_id: None,
        ack_for: None,
        seen_for: None,
        received_at: None,
        group_id: None,
        attachment: None,
        reply_to: None,
        encrypted: None,
    };
    swarm
        .behaviour_mut()
        .request_response
        .send_request(&peer_id, dm);
}
