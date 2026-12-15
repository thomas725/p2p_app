//! Swarm event handler that translates libp2p events to application events

use crate::call_media::MediaSession;
use crate::file_transfer::{
    FILE_TRANSFER_IDLE_TIMEOUT, abandon_idle_transfers, abandon_transfers_from,
    handle_file_transfer, maybe_start_fetch,
};
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{
    AppBehaviour, BroadcastMessage, behavior::AppBehaviourEvent as AppEv, current_timestamp,
    p2plog_debug, p2plog_error,
};
use libp2p::futures::StreamExt;
use libp2p::gossipsub;
use libp2p::swarm::{Swarm, SwarmEvent as Libp2pSwarmEvent};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use tokio::sync::mpsc;

mod dm;
mod groups;
mod shares;
mod signaling;

use self::dm::{
    flush_pending_outbox, handle_request_response, make_ack_dm, prune_dm_dispatch_markers,
    retry_outbox_for_peer_backoff, retry_outbox_rows, send_dm,
};
pub use self::groups::build_group_message_with_reply;
use self::groups::{
    handle_backfill_request, handle_group_message, publish_group, subscribe_to_group,
    unsubscribe_from_group,
};
use self::shares::{handle_share_command, handle_share_lane};
use self::signaling::{
    handle_call_media, handle_call_media_command, handle_call_signal, handle_reaction_signal,
    handle_typing_signal, send_call_signal, send_reaction, send_typing,
};

enum Event {
    Swarm(Box<Libp2pSwarmEvent<AppEv>>),
    // Boxed so the select-loop event stays small; `SwarmCommand` grows with
    // each outbound message field (attachment, reply snapshot, …).
    Command(Box<SwarmCommand>),
    // Periodic store-and-forward retry/prune tick.
    Flush,
}

/// Whether a peer is muted (US-054). Fail-open: an unreadable database never
/// mutes anyone, so this can be called on every event without gating traffic
/// behind a healthy DB.
fn peer_is_blocked(peer_id: &libp2p::PeerId) -> bool {
    crate::blocklist::is_blocked(&peer_id.to_string())
}

/// Resolve the authenticated author of a gossipsub message.
///
/// Gossipsub runs with [`gossipsub::MessageAuthenticity::Signed`], so `source`
/// is the signature-verified publisher. `propagation_source` is only the last
/// hop that forwarded the message to us. Attributing a relayed message to the
/// last hop would show the wrong sender, record the wrong group member, give
/// the same message a different synthetic id on each relay path (breaking
/// dedup), and send the delivery receipt to a peer that never recorded the
/// broadcast recipient row. Unsigned/local messages have no `source`, in which
/// case the last hop is the best available attribution.
#[must_use]
pub const fn gossipsub_author(
    source: Option<libp2p::PeerId>,
    propagation_source: libp2p::PeerId,
) -> libp2p::PeerId {
    match source {
        Some(author) => author,
        None => propagation_source,
    }
}

/// Dispatch a decoded broadcast: surface it as an event attributed to the
/// signed publisher, pull its attachment from the relay that forwarded it
/// (files lane §12), and send a best-effort receipt confirmation to the
/// publisher so it can confirm the right `broadcast_recipients` row.
async fn handle_broadcast_message(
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
async fn handle_identify_received(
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
    // random DHT peers.
    let nickname = crate::nickname::get_self_nickname().ok().flatten();
    let dm = crate::behavior::DirectMessage {
        content: String::new(),
        timestamp: chrono::Utc::now().timestamp(),
        sent_at: None,
        nickname,
        msg_id: Some(crate::gen_msg_id()),
        ack_for: None,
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

/// Refresh the cached DHT routing-table size from Kademlia's k-buckets.
#[cfg(feature = "kad")]
fn refresh_dht_routing(swarm: &mut Swarm<AppBehaviour>) {
    let peers: usize = swarm
        .behaviour_mut()
        .kad
        .kbuckets()
        .map(|bucket| libp2p::kad::KBucketRef::num_entries(&bucket))
        .sum();
    crate::net_diag::record_dht_routing_peers(u32::try_from(peers).unwrap_or(u32::MAX));
}

/// Translate a Kademlia query result into the diagnostics snapshot and, for a
/// final `GetClosestPeers` result, into the app-level lookup event.
#[cfg(feature = "kad")]
async fn handle_kad_query(
    id: libp2p::kad::QueryId,
    result: libp2p::kad::QueryResult,
    last: bool,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match result {
        libp2p::kad::QueryResult::Bootstrap(Ok(_)) => {
            crate::net_diag::record_dht_bootstrap(true);
        }
        libp2p::kad::QueryResult::Bootstrap(Err(e)) => {
            crate::net_diag::record_dht_bootstrap(false);
            p2plog_debug(format!(
                "DHT bootstrap query failed (bootstrap peers may be unreachable): {e}"
            ));
        }
        libp2p::kad::QueryResult::PutRecord(Ok(_)) => {
            crate::net_diag::record_dht_announce_result(true, "Announced to the DHT");
        }
        libp2p::kad::QueryResult::PutRecord(Err(e)) => {
            crate::net_diag::record_dht_announce_result(false, &format!("Announce failed: {e}"));
        }
        libp2p::kad::QueryResult::GetClosestPeers(Ok(ok)) => {
            finish_peer_lookup(id, Ok(ok.peers), last, event_tx, swarm).await;
        }
        libp2p::kad::QueryResult::GetClosestPeers(Err(e)) => {
            finish_peer_lookup(id, Err(e.to_string()), last, event_tx, swarm).await;
        }
        _ => {}
    }
}

#[cfg(feature = "kad")]
fn cache_dht_peer_hints(entries: &[(libp2p::PeerId, Vec<libp2p::Multiaddr>)]) {
    if !public_dht_effectively_enabled() {
        return;
    }
    let Ok(mut conn) = crate::db::sqlite_connect() else {
        return;
    };
    for (peer_id, addrs) in entries {
        if addrs.is_empty() || crate::blocklist::is_blocked(&peer_id.to_string()) {
            continue;
        }
        if let Err(e) =
            crate::dht_routing_cache::upsert_peer(&mut conn, peer_id, addrs, "public_dht", false)
        {
            p2plog_debug(format!(
                "Failed to cache DHT routing hint for {peer_id}: {e}"
            ));
        }
    }
}

#[cfg(feature = "kad")]
async fn finish_peer_lookup(
    id: libp2p::kad::QueryId,
    result: Result<Vec<libp2p::kad::PeerInfo>, String>,
    last: bool,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    if !last {
        return;
    }
    let Some(target) = lookup_queries()
        .lock()
        .map_or(None, |mut queries| queries.remove(&id))
    else {
        return;
    };
    let Ok(peer) = target.parse::<libp2p::PeerId>() else {
        return;
    };
    let (addresses, error) = match result {
        Ok(peers) => {
            let entries = peers
                .into_iter()
                .map(|info| (info.peer_id, info.addrs))
                .collect::<Vec<_>>();
            cache_dht_peer_hints(&entries);
            let addresses = crate::peer_lookup::dial_addresses_for_peer(&peer, entries);
            if let Some(first) = addresses.first() {
                dial_peer(first, swarm);
                (addresses, None)
            } else {
                (addresses, Some("no usable addresses".to_string()))
            }
        }
        Err(error) => (Vec::new(), Some(error)),
    };
    let notice = crate::peer_lookup::result_notice(&target, &addresses, error.as_deref());
    let _ = event_tx
        .send(SwarmEvent::PeerLookupResult {
            peer_id: target,
            addresses,
            error,
        })
        .await;
    p2plog_debug(notice);
}

#[cfg(feature = "kad")]
async fn start_peer_lookup(
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(target) = peer_id.parse::<libp2p::PeerId>() else {
        let _ = event_tx
            .send(SwarmEvent::PeerLookupResult {
                peer_id: peer_id.to_string(),
                addresses: Vec::new(),
                error: Some("invalid peer ID".to_string()),
            })
            .await;
        return;
    };
    let canonical = target.to_string();
    if crate::blocklist::is_blocked(&canonical) {
        let _ = event_tx
            .send(SwarmEvent::PeerLookupResult {
                peer_id: canonical,
                addresses: Vec::new(),
                error: Some("peer is blocked".to_string()),
            })
            .await;
        return;
    }
    let id = swarm.behaviour_mut().kad.get_closest_peers(target);
    if let Ok(mut queries) = lookup_queries().lock() {
        queries.insert(id, canonical);
    }
}

#[cfg(not(feature = "kad"))]
async fn start_peer_lookup(
    peer_id: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
    _swarm: &mut Swarm<AppBehaviour>,
) {
    let _ = event_tx
        .send(SwarmEvent::PeerLookupResult {
            peer_id: peer_id.to_string(),
            addresses: Vec::new(),
            error: Some("Kademlia peer routing is disabled".to_string()),
        })
        .await;
}

/// Publish our peer record to the DHT (rate-limited), so other nodes can find
/// and reach us. The record is keyed by our peer ID and carries the addresses
/// we believe are reachable (confirmed external addresses first).
#[cfg(feature = "kad")]
fn maybe_announce(_swarm: &mut Swarm<AppBehaviour>) {
    // LAN-only mode (US-051): never publish our record to the global DHT.
    if crate::settings::lan_only() {
        return;
    }
    if !crate::net_diag::announce_due() {
        return;
    }
    // Private DHT mode is reserved for a future private swarm where custom
    // records may be valid. Public IPFS/Amino DHT rejects /p2p-chat/peer/...
    // records, so do not spam put_record there; peer routing is used instead.
    crate::net_diag::record_dht_announce_attempt();
    let message = match crate::settings::dht_mode() {
        crate::settings::DhtMode::Private => {
            "Private DHT announcement not implemented yet (peer routing is used)"
        }
        _ => "Not published: public IPFS DHT rejects custom records (peer routing is used)",
    };
    crate::net_diag::record_dht_announce_result(false, message);
}

/// Circuit-relay reservation bookkeeping for one running node.
///
/// A reservation is requested by listening on the relayed address (see
/// `crate::relay`); this tracks the configured relays, which ones we already
/// asked, and the listeners we opened so a closed listener can free the relay
/// for a retry.
#[cfg_attr(not(feature = "relay"), allow(dead_code))]
struct RelayState {
    /// Configured relay multiaddrs (`P2P_RELAY` + the persisted list, each
    /// with `/p2p/<relay-id>`).
    addrs: Vec<libp2p::Multiaddr>,
    /// Relays we have already asked for a reservation.
    requested: std::collections::HashSet<libp2p::PeerId>,
    /// Open relay listeners, so a close can clear its relay's reservation.
    listeners: std::collections::HashMap<libp2p::core::transport::ListenerId, libp2p::PeerId>,
}

impl RelayState {
    fn new() -> Self {
        Self {
            addrs: Vec::new(),
            requested: std::collections::HashSet::new(),
            listeners: std::collections::HashMap::new(),
        }
    }

    /// Load the configured relays and request a reservation with each.
    #[cfg(feature = "relay")]
    fn configure(&mut self, swarm: &mut Swarm<AppBehaviour>) {
        self.addrs = crate::relay::effective_relay_addrs();
        let peers: Vec<libp2p::PeerId> = self
            .addrs
            .iter()
            .filter_map(crate::network_config::multiaddr_peer_id)
            .collect();
        for peer_id in peers {
            self.request_reservation(peer_id, swarm);
        }
    }

    #[cfg(not(feature = "relay"))]
    fn configure(&mut self, _swarm: &mut Swarm<AppBehaviour>) {}

    /// Request a reservation if `peer_id` is one of the configured relays.
    #[cfg(feature = "relay")]
    fn request_reservation(&mut self, peer_id: libp2p::PeerId, swarm: &mut Swarm<AppBehaviour>) {
        if self.requested.contains(&peer_id) {
            return;
        }
        let Some(addr) = self
            .addrs
            .iter()
            .find(|addr| crate::network_config::multiaddr_peer_id(addr) == Some(peer_id))
        else {
            return;
        };
        let Some(listen_addr) = crate::relay::relayed_listen_addr(addr) else {
            return;
        };
        match swarm.listen_on(listen_addr) {
            Ok(listener_id) => {
                self.requested.insert(peer_id);
                self.listeners.insert(listener_id, peer_id);
                crate::net_diag::record_relay_status(&format!(
                    "Requesting reservation via {peer_id}"
                ));
            }
            Err(e) => crate::net_diag::record_relay_status(&format!(
                "Reservation request via {peer_id} failed: {e}"
            )),
        }
    }

    #[cfg(not(feature = "relay"))]
    fn request_reservation(&mut self, _peer_id: libp2p::PeerId, _swarm: &mut Swarm<AppBehaviour>) {}

    /// A relay listener closed: drop the reservation and allow a retry.
    fn on_listener_closed(
        &mut self,
        listener_id: libp2p::core::transport::ListenerId,
        reason: &str,
    ) {
        let Some(peer_id) = self.listeners.remove(&listener_id) else {
            return;
        };
        self.requested.remove(&peer_id);
        crate::net_diag::expire_relay_reservation(&peer_id.to_string());
        crate::net_diag::record_relay_status(&format!("Reservation via {peer_id} ended: {reason}"));
    }
}

async fn handle_swarm_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    relays: &mut RelayState,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(_) => {
            handle_behaviour_event(swarm_event, event_tx, swarm, announced, media).await;
        }
        _ => {
            handle_connection_event(swarm_event, event_tx, swarm, relays, announced).await;
        }
    }
}

async fn handle_behaviour_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(AppEv::Gossipsub(gossipsub::Event::Message {
            propagation_source,
            message,
            ..
        })) => {
            handle_gossipsub_message(message, propagation_source, event_tx, swarm).await;
        }
        other => handle_behaviour_rr_event(other, event_tx, swarm, announced, media).await,
    }
}

async fn handle_behaviour_rr_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
    media: &mut Option<MediaSession>,
) {
    match swarm_event {
        Libp2pSwarmEvent::Behaviour(AppEv::RequestResponse(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("DM", &peer) {
                return;
            }
            handle_request_response(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::RequestResponse(
            libp2p::request_response::Event::OutboundFailure { peer, error, .. },
        )) => {
            p2plog_debug(format!(
                "DM outbound failure to {peer}: {error}; scheduling outbox backoff retry"
            ));
            retry_outbox_for_peer_backoff(&peer.to_string(), swarm);
        }
        Libp2pSwarmEvent::Behaviour(AppEv::DeviceBinding(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("device-binding traffic", &peer) {
                return;
            }
            handle_device_binding(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::DeviceBinding(
            libp2p::request_response::Event::OutboundFailure { peer, error, .. },
        )) => {
            p2plog_debug(format!(
                "Device-binding outbound failure to {peer}: {error}"
            ));
        }
        Libp2pSwarmEvent::Behaviour(AppEv::FriendRequest(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("friend request", &peer) {
                return;
            }
            handle_friend_request(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::CallSignaling(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("call signal", &peer) {
                return;
            }
            handle_call_signal(message, peer, event_tx, swarm, media).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::CallMedia(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("call media", &peer) {
                return;
            }
            handle_call_media(message, peer, event_tx, swarm, media).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Typing(libp2p::request_response::Event::Message {
            peer,
            message,
            ..
        })) => {
            if drop_blocked_lane("typing signal", &peer) {
                return;
            }
            handle_typing_signal(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Reactions(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("reaction signal", &peer) {
                return;
            }
            handle_reaction_signal(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::FileTransfer(
            libp2p::request_response::Event::Message { peer, message, .. },
        )) => {
            if drop_blocked_lane("file transfer", &peer) {
                return;
            }
            handle_file_transfer(message, peer, event_tx, swarm).await;
        }
        Libp2pSwarmEvent::Behaviour(AppEv::Shares(libp2p::request_response::Event::Message {
            peer,
            message,
            ..
        })) => {
            if drop_blocked_lane("file share", &peer) {
                return;
            }
            handle_share_lane(message, peer, event_tx, swarm).await;
        }
        other => handle_discovery_event(other, event_tx, swarm, announced).await,
    }
}

/// Blocklist gate shared by every request-response lane (US-054). Keeping the
/// log text assembled from one label makes it obvious no lane is unguarded.
fn drop_blocked_lane(label: &str, peer: &libp2p::PeerId) -> bool {
    if peer_is_blocked(peer) {
        p2plog_debug(format!("Dropped {label} from blocked peer {peer}"));
        true
    } else {
        false
    }
}

/// Route a verified gossipsub message: blocklist gate first (relay *and*
/// signed publisher), then group/backfill topics, then the broadcast path.
async fn handle_gossipsub_message(
    message: gossipsub::Message,
    propagation_source: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    // Gossipsub verifies the signature of every message (Signed
    // authenticity), so `source` is the true publisher and
    // `propagation_source` is only the peer that relayed it to us.
    let author = gossipsub_author(message.source, propagation_source);
    let propagation_str = propagation_source.to_string();

    // Blocklist (US-054): a muted peer's traffic never reaches the
    // parsers, so nothing it sends can be persisted. Check both the
    // relay (a muted forwarder) and the signed author (a muted
    // publisher whose message arrived via an unmuted relay).
    if peer_is_blocked(&propagation_source) || peer_is_blocked(&author) {
        p2plog_debug(format!(
            "Dropped gossipsub traffic from blocked peer (relay {propagation_str}, author {author})"
        ));
        return;
    }

    // Route per-group control/chat topics (group:<group_id> and the
    // derived group:<group_id>:backfill) before the broadcast path.
    // Backfill goes first: `group:X:backfill` also starts with the
    // group prefix, so the more specific check must win.
    if crate::groups::is_backfill_topic(&message.topic.to_string()) {
        handle_backfill_request(&message, author, swarm);
        return;
    }
    if crate::groups::is_group_topic(&message.topic.to_string()) {
        handle_group_message(message, author, propagation_source, event_tx, swarm).await;
        return;
    }

    if let Ok(bcast) = serde_json::from_slice::<BroadcastMessage>(&message.data) {
        handle_broadcast_message(bcast, author, propagation_source, event_tx, swarm).await;
    } else {
        p2plog_debug(format!(
            "Failed to parse broadcast message from peer {author}"
        ));
    }
}

/// Handle discovery, connection-quality and diagnostic behaviour events:
/// `mDNS`, `ping`, `Identify`, `Kademlia`, `relay`, `AutoNAT` and `DCUtR`.
async fn handle_discovery_event(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
    announced: &mut AnnouncedConnections,
) {
    match swarm_event {
        #[cfg(feature = "mdns")]
        Libp2pSwarmEvent::Behaviour(AppEv::Mdns(libp2p::mdns::Event::Discovered(list))) => {
            handle_mdns_discovered(list, event_tx, swarm).await;
        }
        #[cfg(feature = "mdns")]
        Libp2pSwarmEvent::Behaviour(AppEv::Mdns(libp2p::mdns::Event::Expired(list))) => {
            handle_mdns_expired(list, event_tx).await;
        }
        // Ping results drive connection liveness and the per-peer connection
        // quality shown on the Peer Info page (RTT + loss). The close a ping
        // failure can cause is handled by the ConnectionClosed arm below.
        Libp2pSwarmEvent::Behaviour(AppEv::Ping(libp2p::ping::Event { peer, result, .. })) => {
            record_ping(peer, &result);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Identify(libp2p::identify::Event::Received {
            peer_id,
            info,
            ..
        })) if !peer_is_blocked(&peer_id) => {
            // A blocked peer is not added to the DHT/roster either.
            handle_identify_received(peer_id, &info, swarm, event_tx, announced).await;
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Identify(_)) => {}
        other => handle_discovery_event_tail(other, event_tx, swarm).await,
    }
}

async fn handle_discovery_event_tail(
    swarm_event: Libp2pSwarmEvent<AppEv>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    match swarm_event {
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::RoutingUpdated { .. })) => {
            refresh_dht_routing(swarm);
            maybe_announce(swarm);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::ModeChanged { new_mode })) => {
            crate::net_diag::record_dht_mode(&format!("{new_mode:?}"));
            refresh_dht_routing(swarm);
            maybe_announce(swarm);
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(libp2p::kad::Event::OutboundQueryProgressed {
            id,
            result,
            step,
            ..
        })) => {
            handle_kad_query(id, result, step.last, event_tx, swarm).await;
        }
        #[cfg(feature = "kad")]
        Libp2pSwarmEvent::Behaviour(AppEv::Kad(_)) => {}
        #[cfg(feature = "relay")]
        Libp2pSwarmEvent::Behaviour(AppEv::RelayServer(_)) => {}
        #[cfg(feature = "relay")]
        Libp2pSwarmEvent::Behaviour(AppEv::RelayClient(event)) => {
            handle_relay_client_event(&event);
        }
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(libp2p::autonat::Event::StatusChanged {
            new,
            ..
        })) => {
            handle_autonat_status_changed(new, event_tx, swarm).await;
        }
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(libp2p::autonat::Event::OutboundProbe(
            event,
        ))) => match event {
            libp2p::autonat::OutboundProbeEvent::Response { .. } => {
                crate::net_diag::record_nat_probe(true);
            }
            libp2p::autonat::OutboundProbeEvent::Error { .. } => {
                crate::net_diag::record_nat_probe(false);
            }
            libp2p::autonat::OutboundProbeEvent::Request { .. } => {}
        },
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Autonat(_)) => {}
        #[cfg(feature = "nat")]
        Libp2pSwarmEvent::Behaviour(AppEv::Dcutr(libp2p::dcutr::Event {
            remote_peer_id,
            result,
        })) => {
            let success = result.is_ok();
            crate::net_diag::record_hole_punch(success);
            let _ = event_tx
                .send(SwarmEvent::HolePunchResult {
                    peer_id: remote_peer_id.to_string(),
                    success,
                })
                .await;
        }
        #[cfg(feature = "upnp")]
        Libp2pSwarmEvent::Behaviour(AppEv::Upnp(event)) => match &event {
            libp2p::upnp::Event::NewExternalAddr {
                local_addr,
                external_addr,
            } => {
                crate::p2plog_info(format!("UPnP mapped {local_addr} -> {external_addr}"));
                swarm.add_external_address(external_addr.clone());
            }
            libp2p::upnp::Event::ExpiredExternalAddr {
                local_addr,
                external_addr,
            } => {
                crate::p2plog_info(format!(
                    "UPnP mapping expired {local_addr} -> {external_addr}"
                ));
                swarm.remove_external_address(external_addr);
            }
            libp2p::upnp::Event::GatewayNotFound => {
                crate::p2plog_debug("UPnP gateway not found".to_string());
            }
            libp2p::upnp::Event::NonRoutableGateway => {
                crate::p2plog_debug("UPnP gateway not routable".to_string());
            }
        },
        _ => {}
    }
}

/// Connections we have actually announced to the frontends as `PeerConnected`.
///
/// A blocked peer is disconnected in `handle_connection_established` *before*
/// `PeerConnected` is sent, but libp2p still emits its `ConnectionClosed`. Without
/// this tracker that close would emit an unmatched `PeerDisconnected`, decrementing
/// the frontends' connection count (and recording a phantom session sample) for a
/// peer that was never counted. The count handles libp2p's multiple connections
/// to one peer: every announced connect is balanced by exactly one disconnect.
#[derive(Default)]
struct AnnouncedConnections(HashMap<String, usize>);

impl AnnouncedConnections {
    /// Record a connection that is about to be announced as `PeerConnected`.
    fn on_connected(&mut self, peer_id: &str) {
        let count = self.0.entry(peer_id.to_string()).or_default();
        *count = count.saturating_add(1);
    }

    /// Whether this peer has already been announced as connected.
    fn is_announced(&self, peer_id: &str) -> bool {
        self.0.contains_key(peer_id)
    }

    /// Record a closed connection. Returns `true` only when a matching
    /// `PeerConnected` was previously announced, so the caller may emit a
    /// `PeerDisconnected` event.
    fn on_disconnected(&mut self, peer_id: &str) -> bool {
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

async fn handle_connection_event(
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
fn record_ping(peer: libp2p::PeerId, result: &Result<std::time::Duration, libp2p::ping::Failure>) {
    match result {
        Ok(rtt) => {
            crate::net_diag::record_ping_rtt(&peer.to_string(), rtt.as_secs_f64() * 1000.0);
        }
        Err(_) => crate::net_diag::record_ping_failure(&peer.to_string()),
    }
}

async fn handle_new_listen_addr(address: libp2p::Multiaddr, event_tx: &mpsc::Sender<SwarmEvent>) {
    crate::net_diag::record_listen_addr(&address.to_string());
    let _ = event_tx
        .send(SwarmEvent::ListenAddrEstablished(address.to_string()))
        .await;
}

async fn handle_external_addr_confirmed(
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

#[cfg(feature = "mdns")]
async fn handle_mdns_discovered(
    list: Vec<(libp2p::PeerId, libp2p::Multiaddr)>,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    for (peer_id, multiaddr) in list {
        // Blocklist (US-054): never dial or announce a muted peer, even when
        // it keeps advertising itself on the LAN.
        if peer_is_blocked(&peer_id) {
            continue;
        }
        let _ = event_tx
            .send(SwarmEvent::PeerDiscovered {
                peer_id: peer_id.to_string(),
                addresses: vec![multiaddr.clone()],
            })
            .await;
        swarm.dial(multiaddr.clone()).ok();
        swarm.behaviour_mut().gossipsub.add_explicit_peer(&peer_id);
    }
}

#[cfg(feature = "mdns")]
async fn handle_mdns_expired(
    list: Vec<(libp2p::PeerId, libp2p::Multiaddr)>,
    event_tx: &mpsc::Sender<SwarmEvent>,
) {
    for (peer_id, _multiaddr) in list {
        let _ = event_tx
            .send(SwarmEvent::PeerExpired {
                peer_id: peer_id.to_string(),
            })
            .await;
    }
}

#[cfg(feature = "nat")]
async fn handle_autonat_status_changed(
    new: libp2p::autonat::NatStatus,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let (label, public_addr) = match &new {
        libp2p::autonat::NatStatus::Public(addr) => ("Public", Some(addr.to_string())),
        libp2p::autonat::NatStatus::Private => ("Private", None),
        libp2p::autonat::NatStatus::Unknown => ("Unknown", None),
    };
    if let libp2p::autonat::NatStatus::Public(addr) = new {
        swarm.add_external_address(addr);
    }
    crate::net_diag::record_nat_status(label, public_addr.as_deref());
    let _ = event_tx
        .send(SwarmEvent::NatStatusChanged(label.to_string()))
        .await;
    #[cfg(feature = "kad")]
    maybe_announce(swarm);
}

#[cfg(feature = "relay")]
fn handle_relay_client_event(event: &libp2p::relay::client::Event) {
    match event {
        libp2p::relay::client::Event::ReservationReqAccepted {
            relay_peer_id,
            renewal,
            ..
        } => {
            crate::net_diag::record_relay_reservation(&relay_peer_id.to_string());
            if *renewal {
                crate::net_diag::record_relay_status(&format!(
                    "Reservation renewed via {relay_peer_id}"
                ));
            }
        }
        libp2p::relay::client::Event::OutboundCircuitEstablished { relay_peer_id, .. } => {
            crate::net_diag::record_relay_status(&format!("Outbound circuit via {relay_peer_id}"));
        }
        libp2p::relay::client::Event::InboundCircuitEstablished { src_peer_id, .. } => {
            crate::net_diag::record_relay_status(&format!("Inbound circuit from {src_peer_id}"));
        }
    }
}

/// Query ID → requested peer for in-flight public-DHT lookups. The Kademlia
/// result only carries the key it was asked about, so the app-level request is
/// kept here until the final `GetClosestPeers` result arrives.
#[cfg(feature = "kad")]
static LOOKUP_QUERIES: OnceLock<Mutex<HashMap<libp2p::kad::QueryId, String>>> = OnceLock::new();

#[cfg(feature = "kad")]
fn lookup_queries() -> &'static Mutex<HashMap<libp2p::kad::QueryId, String>> {
    LOOKUP_QUERIES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Verify an incoming claim about **our** device and, only on success, bind it.
///
/// The full enforcement order (about-us check, root materialization without
/// display data, signature verification, binding, then display seams) lives in
/// [`crate::identity::receive_device_binding_claim`] so it can be tested with a
/// plain DB instead of a live swarm. This wrapper only supplies the local
/// identity material the claim must match.
fn verify_and_bind_claim(
    request: &crate::behavior::DeviceBindingRequest,
    sender: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> color_eyre::Result<String> {
    let local_peer_id = swarm.local_peer_id().to_string();
    let local_pubkey = crate::get_libp2p_identity()?.public().encode_protobuf();
    crate::identity::receive_device_binding_claim(
        request,
        &sender.to_string(),
        &local_peer_id,
        &local_pubkey,
    )
}

/// Answer one device-binding request.
///
/// Extracted from [`handle_device_binding`] so the nested request/verify/send
/// chain is one level deep and the response arm of the caller can keep its own
/// peer id for logging (events derive their own copy instead of moving it).
/// Synchronous on purpose: the swarm borrow ends before the caller's `.await`,
/// which keeps the spawned event loop `Send`.
fn answer_device_binding_request(
    request: crate::behavior::DeviceBindingRequest,
    peer: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> (Option<SwarmEvent>, crate::behavior::DeviceBindingAck) {
    match request.kind.as_str() {
        // Advertising device, optionally carrying its account. We never
        // auto-mint a claim here: binding a stranger's device into our user
        // would route DMs addressed to us to them. Surfacing the intro lets
        // the operator decide explicitly.
        "intro" => (
            Some(SwarmEvent::DeviceBindingIntro {
                peer_id: peer.to_string(),
                device_pubkey: request.device_pubkey,
            }),
            crate::behavior::DeviceBindingAck {
                ok: true,
                reason: None,
            },
        ),
        "claim" => match verify_and_bind_claim(&request, peer, swarm) {
            Ok(user_id) => (
                Some(SwarmEvent::DeviceBindingReceived { user_id }),
                crate::behavior::DeviceBindingAck {
                    ok: true,
                    reason: None,
                },
            ),
            Err(e) => (
                None,
                crate::behavior::DeviceBindingAck {
                    ok: false,
                    reason: Some(format!("{e}")),
                },
            ),
        },
        other => (
            None,
            crate::behavior::DeviceBindingAck {
                ok: false,
                reason: Some(format!("unknown device-binding kind: {other}")),
            },
        ),
    }
}

async fn handle_device_binding(
    message: libp2p::request_response::Message<
        crate::behavior::DeviceBindingRequest,
        crate::behavior::DeviceBindingAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let (event, response) = answer_device_binding_request(request, &peer, swarm);
            if let Some(ev) = event {
                let _ = event_tx.send(ev).await;
            }
            let _ = swarm
                .behaviour_mut()
                .device_binding
                .send_response(channel, response);
        }
        libp2p::request_response::Message::Response { response, .. } => {
            if let Some(reason) = response.reason {
                let verdict = if response.ok { "accepted" } else { "rejected" };
                p2plog_debug(format!(
                    "device-binding request {verdict} by {peer_id_str}: {reason}"
                ));
            }
        }
    }
}

/// Verify one friend-request message and decide which frontend event it emits.
///
/// Synchronous on purpose (like [`answer_device_binding_request`]): the swarm
/// borrow ends before the caller's `.await`. No contact is written for an
/// incoming invite; only a matching signed decision can reach
/// [`crate::friend_request::accept_contact`].
fn answer_friend_request_message(
    request: &crate::behavior::FriendRequest,
    peer: &libp2p::PeerId,
    swarm: &Swarm<AppBehaviour>,
) -> (Option<SwarmEvent>, crate::behavior::FriendRequestAck) {
    let reject = |reason: String| {
        (
            None,
            crate::behavior::FriendRequestAck {
                ok: false,
                reason: Some(reason),
            },
        )
    };
    let verified = match crate::friend_request::verify(request, peer) {
        Ok(verified) => verified,
        Err(e) => return reject(format!("invalid friend request: {e}")),
    };
    if request.target_peer_id != swarm.local_peer_id().to_string() {
        return reject("friend request is addressed to another peer".to_string());
    }

    let ack = crate::behavior::FriendRequestAck {
        ok: true,
        reason: None,
    };
    match request.kind.as_str() {
        "invite" => {
            let event = crate::friend_request::store_incoming(verified.request())
                .then(|| crate::friend_request::incoming_event(&verified));
            (event, ack)
        }
        "decision" => {
            let peer_id = peer.to_string();
            if crate::friend_request::take_outgoing(&request.request_id, &peer_id).is_none() {
                return reject("no matching outgoing friend request".to_string());
            }
            let accepted = request.decision.as_deref() == Some("accept");
            if accepted
                && let Err(e) = crate::friend_request::accept_contact(
                    &peer_id,
                    request.display_label.as_deref(),
                    request.account_proof.as_ref(),
                )
            {
                return reject(format!("could not accept friend request: {e}"));
            }
            (
                Some(crate::friend_request::result_event(request, accepted)),
                ack,
            )
        }
        other => reject(format!("unknown friend-request kind: {other}")),
    }
}

async fn handle_friend_request(
    message: libp2p::request_response::Message<
        crate::behavior::FriendRequest,
        crate::behavior::FriendRequestAck,
    >,
    peer: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let peer_id_str = peer.to_string();
    match message {
        libp2p::request_response::Message::Request {
            request, channel, ..
        } => {
            let (event, response) = answer_friend_request_message(&request, &peer, swarm);
            if let Some(ev) = event {
                let _ = event_tx.send(ev).await;
            }
            let _ = swarm
                .behaviour_mut()
                .friend_request
                .send_response(channel, response);
        }
        libp2p::request_response::Message::Response { response, .. } => {
            if let Some(reason) = response.reason {
                let verdict = if response.ok { "accepted" } else { "rejected" };
                p2plog_debug(format!(
                    "friend request {verdict} by {peer_id_str}: {reason}"
                ));
            }
        }
    }
}

/// Build a `BroadcastMessage` from component parts
#[must_use]
pub fn build_broadcast_message(
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
) -> BroadcastMessage {
    build_broadcast_message_with_attachment(content, nickname, msg_id, None)
}

/// Build a `BroadcastMessage` from component parts, optionally with an
/// attachment descriptor (files lane §12).
#[must_use]
pub fn build_broadcast_message_with_attachment(
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
    attachment: Option<crate::files::MessageAttachment>,
) -> BroadcastMessage {
    build_broadcast_message_with_reply(content, nickname, msg_id, attachment, None)
}

/// Build a `BroadcastMessage` carrying an immutable reply snapshot (US-006).
#[must_use]
pub fn build_broadcast_message_with_reply(
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> BroadcastMessage {
    BroadcastMessage {
        content,
        sent_at: Some(current_timestamp()),
        nickname,
        msg_id,
        attachment,
        reply_to: crate::reply::canonicalized_option(reply_to),
    }
}

async fn handle_command(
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
        SwarmCommand::SendReaction { peer_ids, signal } => {
            send_reaction(&peer_ids, signal.as_ref(), swarm);
        }
        SwarmCommand::UnsubscribeGroup { group_id } => unsubscribe_from_group(&group_id, swarm),
        SwarmCommand::Dial { address } => dial_peer(&address, swarm),
        SwarmCommand::LookupPeer { peer_id } => {
            start_peer_lookup(&peer_id, event_tx, swarm).await;
        }
        SwarmCommand::DisconnectPeer { peer_id } => disconnect_peer(&peer_id, swarm),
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

fn handle_outgoing_connection_error(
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

fn handle_incoming_connection_error(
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
fn dial_peer(address: &str, swarm: &mut Swarm<AppBehaviour>) {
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

fn send_device_binding(
    peer_id: &str,
    request: Box<crate::behavior::DeviceBindingRequest>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    if let Ok(peer) = peer_id.parse::<libp2p::PeerId>() {
        if crate::blocklist::is_blocked(&peer.to_string()) {
            p2plog_debug(format!("Refusing to send to blocked peer {peer_id}"));
            return;
        }
        // `send_request` returns the outbound request ID; failures surface as
        // `OutboundFailure` events on the behaviour, so a successful dispatch
        // is all we can assert here.
        let _ = swarm
            .behaviour_mut()
            .device_binding
            .send_request(&peer, *request);
    }
}

/// Send a signed friend invite, skipping blocked peers like every other lane.
fn send_friend_request(
    peer_id: &str,
    request: Box<crate::behavior::FriendRequest>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(peer) = peer_id.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&peer.to_string()) {
        p2plog_debug(format!(
            "Refusing to send friend request to blocked peer {peer_id}"
        ));
        return;
    }
    if let Err(e) = crate::friend_request::track_outgoing(&request) {
        p2plog_debug(format!("Refusing invalid friend request: {e}"));
        return;
    }
    let _ = swarm
        .behaviour_mut()
        .friend_request
        .send_request(&peer, *request);
}

/// Sign and send the local accept/decline for a stored friend invite.
///
/// Acceptance is persisted here (responder side) before the decision leaves the
/// node, so a dropped ack can never leave the two frontends disagreeing about
/// whether the peer is a contact.
fn send_friend_decision(
    request_id: &str,
    responder: &str,
    accepted: bool,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let Ok(peer) = responder.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&peer.to_string()) {
        p2plog_debug(format!(
            "Refusing friend response to blocked peer {responder}"
        ));
        return;
    }
    let Some(invite) = crate::friend_request::take_incoming(request_id, responder) else {
        p2plog_debug(" Ignoring stale friend response".to_string());
        return;
    };
    let decision = match crate::friend_request::decision(&invite, &peer, accepted) {
        Ok(decision) => decision,
        Err(e) => {
            p2plog_debug(format!("Could not sign friend response: {e}"));
            return;
        }
    };
    if accepted
        && let Err(e) = crate::friend_request::accept_contact(
            &decision.target_peer_id,
            invite.display_label.as_deref(),
            invite.account_proof.as_ref(),
        )
    {
        p2plog_debug(format!("Could not persist accepted friend: {e}"));
        return;
    }
    let Ok(target) = decision.target_peer_id.parse::<libp2p::PeerId>() else {
        return;
    };
    if crate::blocklist::is_blocked(&target.to_string()) {
        p2plog_debug(format!("Refusing friend response to blocked peer {target}"));
        return;
    }
    let _ = swarm
        .behaviour_mut()
        .friend_request
        .send_request(&target, decision);
}

/// Public IPFS bootstrap nodes, used only when the operator opts in with
/// `P2P_PUBLIC_DHT` (or lists their own peers).
#[cfg(feature = "kad")]
const PUBLIC_BOOTSTRAP_PEERS: &str = concat!(
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmNnooDu7bfjPFoTZYxMNLWUQJyrVwtbZg5gBMjTezGAJN,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmQCU2EcMqAqQPR2i9bChDtGNJchTbq5TbXJJ16u19uLTa,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmbLHAnMoJPWSCR5Zhtx6BHJX9KiKNN6tpvbUcqanj75Nb,",
    "/dnsaddr/bootstrap.libp2p.io/p2p/QmcZf59bWwK5XFi76CZX8cbJ4BhTzzA3gU1ZjYZcYW3dwt,"
);

/// Bootstrap multiaddrs to dial at node start.
///
/// Precedence, highest first:
///
/// 1. `P2P_BOOTSTRAP` — when the variable is **set** it wins outright, even
///    when empty (that is the documented way to disable bootstrapping and
///    ignore the persisted list).
/// 2. The persisted `network_peers` list of kind `bootstrap`, editable from
///    Settings in both frontends.
/// 3. The public IPFS bootstrap nodes, only when public discovery is opted in
///    — either `P2P_PUBLIC_DHT` or the persisted first-run/Settings choice.
///    A falsey `P2P_PUBLIC_DHT` overrides the persisted choice; an absent value
///    leaves it in control. A default install stays LAN-only (mDNS) and
///    generates no global DHT traffic.
#[cfg(feature = "kad")]
fn bootstrap_addrs() -> Vec<libp2p::Multiaddr> {
    // LAN-only mode (US-051): no internet bootstrap, regardless of env or
    // persisted entries. mDNS and manual direct dials still work.
    if crate::settings::lan_only() {
        return Vec::new();
    }
    if let Ok(value) = std::env::var("P2P_BOOTSTRAP") {
        return parse_bootstrap_addrs(&value);
    }
    let stored = crate::network_config::stored_bootstrap_addrs();
    if !stored.is_empty() {
        return stored;
    }
    let public_enabled = crate::settings::public_dht_env_override()
        .unwrap_or_else(crate::settings::public_dht_enabled);
    if public_enabled {
        return parse_bootstrap_addrs(PUBLIC_BOOTSTRAP_PEERS);
    }
    Vec::new()
}

#[cfg(feature = "kad")]
fn public_dht_effectively_enabled() -> bool {
    if crate::settings::lan_only() {
        return false;
    }
    crate::settings::public_dht_env_override().unwrap_or_else(crate::settings::public_dht_enabled)
}

#[cfg(feature = "kad")]
fn dial_cached_dht_hints(swarm: &mut Swarm<AppBehaviour>) {
    let Ok(mut conn) = crate::db::sqlite_connect() else {
        return;
    };
    let hints = match crate::dht_routing_cache::load_startup_hints(
        &mut conn,
        crate::dht_routing_cache::DEFAULT_HINT_LIMIT,
    ) {
        Ok(hints) => {
            crate::dht_routing_cache::refresh_net_diag_count(&mut conn);
            hints
        }
        Err(e) => {
            crate::dht_routing_cache::refresh_net_diag_count(&mut conn);
            p2plog_debug(format!("Failed to load DHT routing cache: {e}"));
            return;
        }
    };
    let local_peer = *swarm.local_peer_id();
    let mut dialed = 0_usize;
    for hint in hints {
        let Ok(peer_id) = hint.peer_id.parse::<libp2p::PeerId>() else {
            continue;
        };
        if peer_id == local_peer || crate::blocklist::is_blocked(&peer_id.to_string()) {
            continue;
        }
        for addr in hint.addresses {
            let Ok(mut ma) = addr.parse::<libp2p::Multiaddr>() else {
                continue;
            };
            if !addr.ends_with(&format!("/p2p/{peer_id}")) {
                ma.push(libp2p::multiaddr::Protocol::P2p(peer_id));
            }
            if swarm.dial(ma.clone()).is_ok() {
                dialed = dialed.saturating_add(1);
            }
            swarm.behaviour_mut().kad.add_address(&peer_id, ma);
        }
    }
    if dialed > 0 {
        p2plog_debug(format!(
            "Dialed {dialed} cached DHT routing hint address(es)"
        ));
    }
}

/// Parse a comma-separated bootstrap list, dropping entries that do not parse.
#[cfg(feature = "kad")]
fn parse_bootstrap_addrs(list: &str) -> Vec<libp2p::Multiaddr> {
    let mut addrs: Vec<libp2p::Multiaddr> = Vec::new();
    for addr in list.split(',') {
        let addr = addr.trim();
        if addr.is_empty() {
            continue;
        }
        if let Ok(ma) = addr.parse::<libp2p::Multiaddr>() {
            if !addrs.contains(&ma) {
                addrs.push(ma);
            }
        } else {
            p2plog_debug(format!("Invalid bootstrap multiaddr: {addr}"));
        }
    }
    addrs
}

/// Spawns the swarm handler task that processes libp2p events
/// and translates them to app-level `SwarmEvent` messages.
///
/// The returned sender can be used to send `SwarmCommand` (Publish, `SendDm`).
pub fn spawn_swarm_handler(
    mut swarm: Swarm<AppBehaviour>,
    topic: String,
) -> (
    tokio::task::JoinHandle<()>,
    mpsc::Receiver<SwarmEvent>,
    mpsc::Sender<SwarmCommand>,
) {
    let (event_tx, event_rx) = mpsc::channel(100);
    let (cmd_tx, mut cmd_rx) = mpsc::channel::<SwarmCommand>(100);

    let handle = tokio::spawn(async move {
        // Bootstrap (US-050): dial peers so the node can join a public network
        // instead of staying LAN-only. See `bootstrap_addrs` for the source
        // precedence (env var → persisted list → opt-in public IPFS nodes).
        // The Kademlia behaviour is forced into client mode (see behavior.rs),
        // so we route through the public DHT without storing/serving its
        // records.
        #[cfg(feature = "kad")]
        {
            let addrs = bootstrap_addrs();
            if crate::settings::lan_only() {
                p2plog_debug("DHT bootstrap disabled: LAN-only mode is enabled".to_string());
            } else if addrs.is_empty() {
                p2plog_debug(
                    "DHT bootstrap disabled: no bootstrap peers configured (enable Public DHT/global peer discovery or add bootstrap peers)".to_string(),
                );
            } else {
                p2plog_debug(format!("Dialing {} DHT bootstrap peer(s)", addrs.len()));
                for addr in addrs {
                    p2plog_debug(format!("Dialing bootstrap peer: {addr}"));
                    if let Err(e) = swarm.dial(addr.clone()) {
                        p2plog_debug(format!("Failed to dial bootstrap peer {addr}: {e}"));
                    }
                }
            }
            // Load cached public-DHT routing hints (separate from contacts/peers)
            // and dial them to warm routing across restarts/cold starts.
            if public_dht_effectively_enabled() {
                dial_cached_dht_hints(&mut swarm);
            } else if let Ok(mut conn) = crate::db::sqlite_connect() {
                crate::dht_routing_cache::refresh_net_diag_count(&mut conn);
            }
        }
        // Circuit-relay reservations (US-050 follow-up 2): listen on the
        // relayed address of every relay configured in `P2P_RELAY`. That both
        // dials the relay (the relay transport dials it if not connected) and
        // requests a reservation; the listener renews it until it closes.
        let mut relays = RelayState::new();
        relays.configure(&mut swarm);

        // Store-and-forward: periodically retry sealed DMs that never got an
        // ack and prune expired rows. The first tick fires immediately (useful
        // after a restart); `Skip` keeps a busy node from stacking catch-ups.
        let mut flush_ticker = tokio::time::interval(std::time::Duration::from_secs(30));
        flush_ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut announced = AnnouncedConnections::default();

        // One media session at a time, owned by the swarm loop like the call
        // signaling state: frontends only send commands and receive decoded
        // PCM events, they never hold a session of their own.
        let mut media: Option<MediaSession> = None;
        loop {
            let event = tokio::select! {
                swarm_event = swarm.select_next_some() => Some(Event::Swarm(Box::new(swarm_event))),
                Some(cmd) = cmd_rx.recv() => Some(Event::Command(Box::new(cmd))),
                _ = flush_ticker.tick() => Some(Event::Flush),
                else => None,
            };

            match event {
                Some(Event::Swarm(swarm_event)) => {
                    handle_swarm_event(
                        *swarm_event,
                        &event_tx,
                        &mut swarm,
                        &mut relays,
                        &mut announced,
                        &mut media,
                    )
                    .await;
                }
                Some(Event::Command(cmd)) => {
                    handle_command(*cmd, &mut swarm, &topic, &mut media, &event_tx).await;
                }
                Some(Event::Flush) => {
                    flush_pending_outbox(&mut swarm);
                    // Backstop for pulls whose request failed without a
                    // disconnect (an outbound timeout/protocol error produces
                    // no `"error"` response in the files lane).
                    abandon_idle_transfers(FILE_TRANSFER_IDLE_TIMEOUT);
                    // Dispatch markers only bridge the async-persist window;
                    // older ones are covered by the DB dedup and can be freed.
                    prune_dm_dispatch_markers();
                }
                None => break,
            }
        }
    });

    (handle, event_rx, cmd_tx)
}

#[cfg(test)]
#[path = "../tests/unit/unit_swarm_handler.rs"]
mod tests;
