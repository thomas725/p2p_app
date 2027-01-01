//! Outbound command dispatch, split out of [`super`].
//!
//! Every `SwarmCommand` arm: broadcast publish, DM/group/share/call/typing/
//! reaction sends (delegated to their lane submodules), dial/disconnect, and
//! connection-error classification.

use super::build_broadcast_message_with_reply;
use super::discovery::{apply_dht_mode, start_peer_lookup};
use super::dm::{retry_outbox_rows, send_dm, send_seen_receipt};
use super::groups::{
    publish_group, publish_group_receipt, subscribe_to_group, unsubscribe_from_group,
};
use super::shares::handle_share_command;
use super::signaling::{handle_call_media_command, send_call_signal, send_reaction, send_typing};
use super::trust::{send_device_binding, send_friend_decision, send_friend_request};
use crate::behavior::AppBehaviour;
use crate::call_media::MediaSession;
use crate::current_timestamp;
use crate::p2plog_debug;
use crate::p2plog_error;
use crate::types::{SwarmCommand, SwarmEvent};
use libp2p::gossipsub;
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

pub(super) async fn handle_command(
    cmd: SwarmCommand,
    swarm: &mut Swarm<AppBehaviour>,
    topic: &str,
    media: &mut Option<MediaSession>,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    match cmd {
        SwarmCommand::Publish {
            content,
            nickname,
            msg_id,
            attachment,
            reply_to,
        } => publish_broadcast(
            content, nickname, msg_id, attachment, reply_to, swarm, topic,
        ),
        SwarmCommand::SendDm {
            peer_id,
            content,
            nickname,
            msg_id,
            ack_for,
            attachment,
            reply_to,
        } => send_dm(
            &peer_id,
            crate::DirectMessage {
                content,
                timestamp: chrono::Utc::now().timestamp(),
                sent_at: Some(current_timestamp()),
                nickname,
                msg_id,
                ack_for,
                seen_for: None,
                received_at: None,
                group_id: None,
                attachment,
                reply_to,
                encrypted: None,
            },
            swarm,
        ),
        SwarmCommand::RetryOutbox { peer_id } => match crate::dm_outbox::pending_for(&peer_id) {
            Ok(rows) => retry_outbox_rows(rows, swarm),
            Err(e) => {
                crate::p2plog_debug(format!("Failed to load pending DMs for retry: {e}"));
            }
        },
        SwarmCommand::PublishGroup {
            group_id,
            content,
            nickname,
            msg_id,
            attachment,
            reply_to,
        } => publish_group(
            content, nickname, msg_id, group_id, attachment, reply_to, swarm,
        ),
        SwarmCommand::SubscribeGroup { group_id } => subscribe_to_group(&group_id, swarm),
        SwarmCommand::SendDeviceBinding { peer_id, request } => {
            send_device_binding(&peer_id, request, swarm);
        }
        SwarmCommand::SendFriendRequest { peer_id, request } => {
            send_friend_request(&peer_id, request, swarm);
        }
        SwarmCommand::RespondFriendRequest {
            request_id,
            responder,
            accepted,
        } => send_friend_decision(&request_id, &responder, accepted, swarm),
        SwarmCommand::SendCallSignal { peer_id, signal } => {
            send_call_signal(&peer_id, *signal, swarm);
        }
        cmd @ (SwarmCommand::StartCallMedia { .. }
        | SwarmCommand::StopCallMedia
        | SwarmCommand::SendCallMedia { .. }
        | SwarmCommand::SetCallMediaMute { .. }) => handle_call_media_command(cmd, media, swarm),
        SwarmCommand::SendTyping { peer_id, is_typing } => {
            send_typing(&peer_id, is_typing, swarm);
        }
        SwarmCommand::SendSeenReceipt { peer_id, msg_id } => {
            send_seen_receipt(&peer_id, &msg_id, swarm);
        }
        SwarmCommand::SendGroupSeenReceipt { group_id, msg_id } => {
            publish_group_receipt(&group_id, None, Some(&msg_id), swarm);
        }
        SwarmCommand::SendReaction { peer_ids, signal } => {
            send_reaction(&peer_ids, signal.as_ref(), swarm);
        }
        SwarmCommand::UnsubscribeGroup { group_id } => unsubscribe_from_group(&group_id, swarm),
        SwarmCommand::Dial { address } => dial_peer(&address, swarm),
        SwarmCommand::LookupPeer { peer_id } => {
            start_peer_lookup(&peer_id, event_tx, swarm).await;
        }
        SwarmCommand::DisconnectPeer { peer_id } => disconnect_peer(&peer_id, swarm),
        SwarmCommand::ApplyDhtMode => apply_dht_mode(swarm),
        cmd @ (SwarmCommand::ListShares { .. }
        | SwarmCommand::RequestShareManifest { .. }
        | SwarmCommand::SendShareOffer { .. }
        | SwarmCommand::PublishShareSnapshot { .. }) => handle_share_command(cmd, swarm),
    }
}

fn publish_broadcast(
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
    swarm: &mut Swarm<AppBehaviour>,
    topic: &str,
) {
    let msg = build_broadcast_message_with_reply(content, nickname, msg_id, attachment, reply_to);
    if let Ok(json) = serde_json::to_string(&msg) {
        match swarm
            .behaviour_mut()
            .gossipsub
            .publish(gossipsub::IdentTopic::new(topic), json.as_bytes())
        {
            Ok(gossipsub::MessageId(id)) => {
                p2plog_debug(format!(
                    "Published broadcast: {}",
                    String::from_utf8_lossy(&id)
                ));
            }
            Err(e) => {
                p2plog_error(format!("Failed to publish: {e:?}"));
            }
        }
    }
}

/// Close the live connection to a peer (blocklist toggle, US-054).
fn disconnect_peer(peer_id: &str, swarm: &mut Swarm<AppBehaviour>) {
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        let _ = swarm.disconnect_peer_id(peer);
        p2plog_debug(format!("Disconnected blocked peer {peer_id}"));
    }
}

fn classify_dial_error_text(msg: &str) -> &'static str {
    let lower = msg.to_lowercase();
    if lower.contains("denied") || lower.contains("not permitted") || lower.contains("permission") {
        "denied"
    } else if lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("deadline has elapsed")
    {
        "timeout"
    } else if lower.contains("connection refused") {
        "connection refused"
    } else if lower.contains("no addresses") || lower.contains("no route") {
        "unreachable"
    } else {
        "other"
    }
}

pub(super) fn handle_outgoing_connection_error(
    peer_id: Option<libp2p::PeerId>,
    error: &impl std::fmt::Display,
) {
    let msg = error.to_string();
    let kind = classify_dial_error_text(&msg);
    // Public DHT walks dial many peers with incompatible transports; logging
    // every refusal/mismatch floods the log. Keep denied attempts visible.
    if kind != "denied" {
        return;
    }
    let peer = peer_id.map_or_else(|| "unknown peer".to_string(), |p| p.to_string());
    p2plog_debug(format!(
        "Outgoing connection failed ({kind}) to {peer}: {msg}"
    ));
}

pub(super) fn handle_incoming_connection_error(
    send_back_addr: &libp2p::Multiaddr,
    error: &impl std::fmt::Display,
) {
    let msg = error.to_string();
    let kind = classify_dial_error_text(&msg);
    if kind != "denied" {
        return;
    }
    p2plog_debug(format!(
        "Incoming connection failed ({kind}) from {send_back_addr}: {msg}"
    ));
}

/// Dial a peer by multiaddr (manual peer address entry, US-053).
pub(super) fn dial_peer(address: &str, swarm: &mut Swarm<AppBehaviour>) {
    match address.trim().parse::<libp2p::Multiaddr>() {
        Ok(addr) => {
            if crate::network_config::multiaddr_peer_id(&addr)
                .is_some_and(|peer| crate::blocklist::is_blocked(&peer.to_string()))
            {
                p2plog_debug(format!("Refusing to dial blocked peer in {addr}"));
                return;
            }
            match swarm.dial(addr.clone()) {
                Ok(()) => p2plog_debug(format!("Dialing {addr}")),
                Err(e) => p2plog_error(format!("Failed to dial {addr}: {e}")),
            }
        }
        Err(e) => p2plog_error(format!("Invalid multiaddr {address}: {e}")),
    }
}
