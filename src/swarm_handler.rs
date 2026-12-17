//! Swarm event handler that translates libp2p events to application events

use crate::call_media::MediaSession;
use crate::file_transfer::{FILE_TRANSFER_IDLE_TIMEOUT, abandon_idle_transfers, maybe_start_fetch};
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{
    AppBehaviour, BroadcastMessage, behavior::AppBehaviourEvent as AppEv, current_timestamp,
    p2plog_debug,
};
use libp2p::futures::StreamExt;
use libp2p::swarm::{Swarm, SwarmEvent as Libp2pSwarmEvent};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use tokio::sync::mpsc;

mod connection;
mod discovery;
mod dispatch;
mod dm;
mod events;
mod groups;
mod shares;
mod signaling;
mod trust;

use self::connection::AnnouncedConnections;
#[cfg(all(feature = "kad", test))]
use self::discovery::parse_bootstrap_addrs;
#[cfg(feature = "kad")]
use self::discovery::{bootstrap_addrs, dial_cached_dht_hints, public_dht_effectively_enabled};
use self::dispatch::handle_command;
use self::dm::{flush_pending_outbox, make_ack_dm, prune_dm_dispatch_markers, retry_outbox_rows};
#[cfg(test)]
use self::events::drop_blocked_lane;
use self::events::handle_swarm_event;
pub use self::groups::build_group_message_with_reply;
#[cfg(test)]
use libp2p::gossipsub;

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

/// Query ID → requested peer for in-flight public-DHT lookups. The Kademlia
/// result only carries the key it was asked about, so the app-level request is
/// kept here until the final `GetClosestPeers` result arrives.
#[cfg(feature = "kad")]
static LOOKUP_QUERIES: OnceLock<Mutex<HashMap<libp2p::kad::QueryId, String>>> = OnceLock::new();

#[cfg(feature = "kad")]
fn lookup_queries() -> &'static Mutex<HashMap<libp2p::kad::QueryId, String>> {
    LOOKUP_QUERIES.get_or_init(|| Mutex::new(HashMap::new()))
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
