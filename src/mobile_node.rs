//! Mobile node: manages the libp2p swarm lifecycle for Android/iOS.
//!
//! The swarm runs on a background tokio task. Commands are sent via MPSC,
//! events are polled by Dart via `poll_event()`.

#[cfg(test)]
use crate::mark_message_sent;
#[cfg(test)]
use crate::messages::MessageMeta;
#[cfg(test)]
use crate::save_message_with_meta;
use crate::types::{SwarmCommand, SwarmEvent};
use crate::{
    CHAT_TOPIC, build_swarm, ensure_self_nickname, get_local_peer_id, get_network_size,
    p2plog_debug, spawn_swarm_handler,
};
#[cfg(test)]
use chat::message_to_chat;
use libp2p::gossipsub;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use tokio::sync::mpsc;

#[flutter_rust_bridge::frb(ignore)]
mod chat;
mod event_json;
pub(super) use chat::{
    attachment_from_row, hydrate_group_reactions, message_timestamps, mobile_attachment,
    sender_nickname_label, store_send_attachment,
};

/// Channel and direction of a chat row.
///
/// Grouped so [`ChatMessage`] stays under clippy's bool limit; `serde(flatten)`
/// keeps the web JSON keys (`isBroadcast`, `sent`) exactly as before, and Dart
/// keeps its old property names through a hand-written extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageOrigin {
    /// True for a gossipsub broadcast, false for DMs and group messages.
    pub is_broadcast: bool,
    /// True for messages we sent, false for incoming ones.
    pub sent: bool,
}

/// Mobile mirror of [`crate::files::MessageAttachment`] (files lane §12).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileAttachment {
    /// SHA-256 hex of the file bytes (content address)
    pub file_id: String,
    /// Original filename the sender advertised
    pub name: String,
    /// Total byte length
    pub size: i64,
    /// Human-readable label for `size` (`2 KiB`, `64 MiB`), produced by the
    /// canonical `files::format_file_size` so the Flutter chip does no byte
    /// math of its own.
    pub size_label: String,
    /// Canonical `[file] name (size)` chip text, reused verbatim for
    /// attachment-only reply previews so no frontend assembles it.
    pub chip: String,
    /// Best-effort MIME type hint (`None` when unknown)
    pub mime: Option<String>,
}

/// One chat message row shared by the broadcast, DM and group screens.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    /// Database row ID (unique per message).
    pub id: i32,
    /// Message body, or the canonical file chip for an attachment-only row.
    pub content: String,
    /// Peer ID of the sender (incoming) or partner (outgoing DM), if known.
    pub peer_id: Option<String>,
    /// Channel and direction of this row (flat in the serialized form).
    #[serde(flatten)]
    pub origin: ChatMessageOrigin,
    /// Intended recipient of an outgoing DM, if any.
    pub target_peer: Option<String>,
    /// Stable wire message ID, used for dedup and delivery receipts.
    pub msg_id: Option<String>,
    /// Immutable reply snapshot (US-006); `None` for an ordinary message.
    pub reply_to: Option<crate::ReplyRef>,
    /// Send time as `HH:MM` (from the Unix-seconds wire value), if recorded.
    pub sent_at: Option<String>,
    /// Time the row was stored, formatted for display.
    pub created_at: String,
    /// Display label for the sender, when the nickname is known.
    pub sender_nickname: Option<String>,
    /// Attachment descriptor, if the message carries a file.
    pub attachment: Option<MobileAttachment>,
    /// True when the body arrived sealed end to end (US-042).
    pub encrypted: bool,
    /// True once a recipient acknowledged this (outgoing) message. A kind-2
    /// read receipt lands here too (a read implies delivery); the "seen"
    /// distinction is answered by [`crate::api::dm_seen_message_ids`].
    pub confirmed: bool,
    /// True when the body was edited locally after sending (US-005).
    pub edited: bool,
    /// Round-trip latency of a *live* incoming message.
    pub latency: Option<String>,
    /// Aggregated reactions on this message (US-008).
    pub reactions: Vec<crate::reactions::ReactionSummary>,
}

/// One message-history search hit, shared by the Flutter/web search surfaces.
///
/// Every display string (sender label, snippet, timestamp) is produced by
/// Rust from the canonical chat formatting rules, so a frontend only renders
/// rows and never rebuilds them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSearchResult {
    /// DB row id of the hit (`messages` or `group_messages`).
    pub message_id: i32,
    /// True when the hit is a `group_messages` row.
    pub is_group: bool,
    /// Group id of a group hit (`None` otherwise).
    pub group_id: Option<String>,
    /// Sender peer id (incoming) or conversation partner (outgoing DM);
    /// `None` for our own broadcast rows.
    pub peer_id: Option<String>,
    /// Canonical sender display label (nickname → `Me` for own rows →
    /// short peer-id tail → `Unknown`).
    pub sender_label: String,
    /// Body rendered exactly like a transcript row (attachment chip for
    /// attachment-only rows, edited marker, `[e2e] ` prefix when sealed).
    pub snippet: String,
    /// `HH:MM` send time when recorded, else the stored timestamp.
    pub timestamp: String,
    /// True when this row was sent by us.
    pub sent: bool,
}

#[cfg(test)]
use event_json::default_event;
use event_json::event_to_json;

static NODE: OnceLock<Mutex<MobileNode>> = OnceLock::new();
static START_NODE_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// Live set of peers currently connected to this node. Used to attribute
/// broadcasts we send to the peers that were online to receive them, and to
/// remember the most recent disconnection. Shared with the TUI via
/// [`crate::connected::ConnectedTracker`] so both frontends agree on what
/// counts as "currently connected".
pub(super) static CONNECTED_PEERS: LazyLock<Mutex<crate::connected::ConnectedTracker>> =
    LazyLock::new(|| Mutex::new(crate::connected::ConnectedTracker::new()));

struct MobileNode {
    /// Broadcast fan-out of swarm events so multiple frontends (web poller,
    /// TUI, ...) can all receive every event instead of fighting over a
    /// single `mpsc` receiver.
    event_broadcast: Option<tokio::sync::broadcast::Sender<SwarmEvent>>,
    /// Receiver handed to [`poll_event`] (the web/Flutter consumer).
    poll_receiver: Option<tokio::sync::broadcast::Receiver<SwarmEvent>>,
    cmd_tx: Option<mpsc::Sender<SwarmCommand>>,
    peer_id: String,
    runtime: Option<tokio::runtime::Runtime>,
}

/// Start the p2p node with an explicit DB path.
/// Returns the local peer ID.
#[flutter_rust_bridge::frb(ignore)]
pub fn start_node(db_path: String) -> Result<String, String> {
    start_node_impl(Some(db_path))
}

/// Start the p2p node using automatic DB selection (lock-based, same as TUI).
/// Scans CWD for unlocked .db files, picks the first one, or creates a new one.
/// Returns the local peer ID.
///
/// This creates a dedicated tokio runtime, so callers already running inside
/// a runtime must call it from a blocking thread (e.g. `spawn_blocking`) or
/// before creating their own runtime (as `p2p_chat_server` does).
#[flutter_rust_bridge::frb(ignore)]
pub fn start_node_auto() -> Result<String, String> {
    start_node_impl(None)
}

fn lock_node_mutex<T>(mu: &Mutex<T>) -> MutexGuard<'_, T> {
    match mu.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Run `f` with the running node's command sender, or return `None` when the
/// node has not started or its command lane has closed (during shutdown).
///
/// Every command-queueing surface used to repeat the `NODE.get()` → lock →
/// `cmd_tx.as_ref()` dance; this keeps that lifecycle check in one place and
/// holds the node lock only for the duration of `f`.
fn with_cmd_tx<T>(f: impl FnOnce(&mpsc::Sender<SwarmCommand>) -> T) -> Option<T> {
    let tx = {
        let node = lock_node_mutex(NODE.get()?);
        node.cmd_tx.clone()?
    }; // release the node lock before a potentially blocking send
    Some(f(&tx))
}

/// Queue a command without blocking, returning whether it was accepted.
/// Fire-and-forget callers can ignore the bool; `send_typing` uses it to report
/// a stopped node.
fn try_send_cmd(cmd: SwarmCommand) -> bool {
    with_cmd_tx(|tx| tx.try_send(cmd).is_ok()).unwrap_or(false)
}

/// Queue a command that must reach the swarm, returning whether it was accepted.
fn blocking_send_cmd(cmd: SwarmCommand) -> bool {
    with_cmd_tx(|tx| tx.blocking_send(cmd).is_ok()).unwrap_or(false)
}

fn start_node_impl(db_path: Option<String>) -> Result<String, String> {
    let _start_guard = lock_node_mutex(&START_NODE_LOCK);
    if let Some(existing) = NODE.get() {
        let node = lock_node_mutex(existing);
        if node.cmd_tx.is_some() {
            return Ok(node.peer_id.clone());
        }
    }

    // Initialize logging - capture messages for the Flutter Log tab
    crate::logging::init_logging();
    // Register a no-op callback so logs go into the buffer (Flutter polls get_logs())
    // Previously buffered logs are replayed immediately.
    let cb: Arc<dyn Fn(String) + Send + Sync> = Arc::new(|_msg| {});
    crate::logging::register_log_callback(cb);

    if let Some(path) = db_path {
        crate::mobile_api::init_mobile_database(path)?;
    } else {
        // No path: use lock-based DB selection (same as TUI)
        crate::init_database().map_err(|e| e.to_string())?;
    }

    // Generate and persist a random nickname on first start (same as TUI)
    if let Err(e) = ensure_self_nickname() {
        p2plog_debug(format!("Failed to ensure self nickname: {e}"));
    }

    // Provision a user identity for this install (idempotent): creates the
    // users row keyed by a generated account keypair and self-binds the local
    // device. Later starts just return the existing account and never change
    // the account root, so every install is a holder that can mint device
    // bindings and accept sibling devices. Seed the announced user-level
    // nickname from the install's self nickname ensured above.
    let self_nickname = crate::get_self_nickname().ok().flatten();
    if let Err(e) = crate::identity::provision_my_user(None, self_nickname.as_deref()) {
        p2plog_debug(format!("Failed to provision user identity: {e}"));
    }

    // Create a dedicated tokio runtime — FRB may call us from a non-tokio thread,
    // but mDNS/swarm need a reactor.
    crate::net_diag::reset();
    let runtime =
        tokio::runtime::Runtime::new().map_err(|e| format!("Failed to create runtime: {e}"))?;

    // Block on swarm setup: build_swarm (mDNS), listen, subscribe, spawn handler.
    // tokio::spawn inside block_on uses this runtime; keeping it alive keeps the task alive.
    let (event_rx, cmd_tx, peer_id) = runtime.block_on(async {
        let network_size = get_network_size().map_err(|e| e.to_string())?;
        let mut swarm =
            build_swarm(network_size).map_err(|e| format!("Failed to build swarm: {e}"))?;

        // Sweep dead attachment blobs (files lane §12): `.part` partials from
        // interrupted pulls plus orphaned blobs nothing references any more.
        // No-op unless the `attachment-gc` Cargo feature is on.
        if let Err(e) = crate::file_transfer::gc_stale_attachments() {
            p2plog_debug(format!("attachment GC failed: {e}"));
        }

        let topic = gossipsub::IdentTopic::new(CHAT_TOPIC);
        let mut listen_addrs = vec![
            "/ip4/0.0.0.0/tcp/0".to_string(),
            "/ip6/::/tcp/0".to_string(),
        ];
        #[cfg(feature = "quic")]
        {
            listen_addrs.push("/ip4/0.0.0.0/udp/0/quic-v1".to_string());
            listen_addrs.push("/ip6/::/udp/0/quic-v1".to_string());
        }
        for addr in listen_addrs {
            match addr.parse::<libp2p::Multiaddr>() {
                Ok(multiaddr) => {
                    if let Err(e) = swarm.listen_on(multiaddr) {
                        p2plog_debug(format!("Failed to listen on {addr}: {e}"));
                    }
                }
                Err(e) => p2plog_debug(format!("Invalid listen addr {addr}: {e}")),
            }
        }
        swarm
            .behaviour_mut()
            .gossipsub
            .subscribe(&topic)
            .map_err(|e| format!("Failed to subscribe: {e}"))?;

        let (_handle, event_rx, cmd_tx) = spawn_swarm_handler(swarm, CHAT_TOPIC.to_string());

        // Re-join every group persisted in the local database: the swarm only
        // receives group traffic for topics it is subscribed to, so saved groups
        // must be re-subscribed on every startup.
        for summary in crate::groups::list_groups_with_member_counts()
            .map_err(|e| format!("Failed to list saved groups: {e}"))?
        {
            p2plog_debug(format!(
                "Subscribing to saved group {} ({})",
                summary.group.display_name, summary.group.group_id
            ));
            let _ = cmd_tx
                .send(SwarmCommand::SubscribeGroup {
                    group_id: summary.group.group_id.clone(),
                })
                .await;
        }

        let pid = get_local_peer_id().map_err(|e| e.to_string())?.to_string();

        Ok::<_, String>((event_rx, cmd_tx, pid))
    })?;

    // Fan out swarm events to multiple consumers (web poller, TUI, ...) via a
    // broadcast channel. Side effects (saving peers, nickname exchange, ...)
    // run exactly once in the forwarder task so consumers stay read-only.
    let (broadcast_tx, _) = tokio::sync::broadcast::channel::<SwarmEvent>(256);
    let broadcast_for_forwarder = broadcast_tx.clone();
    runtime.spawn(forward_swarm_events(
        event_rx,
        cmd_tx.clone(),
        broadcast_for_forwarder,
    ));

    let new_node = MobileNode {
        event_broadcast: Some(broadcast_tx.clone()),
        poll_receiver: Some(broadcast_tx.subscribe()),
        cmd_tx: Some(cmd_tx),
        peer_id: peer_id.clone(),
        runtime: Some(runtime),
    };

    // NODE is an OnceLock, so it can only be initialized once. On the first
    // start it is empty; on a restart (after stop_node) it already holds the
    // previous, now-inactive node. Replacing the inner value keeps the new
    // runtime and swarm handler alive — calling NODE.set here would fail
    // (already set) and silently drop the new node, killing the relaunched
    // swarm so its listen addresses (and all events) never come back.
    match NODE.get() {
        Some(existing) => {
            let mut g = lock_node_mutex(existing);
            *g = new_node;
        }
        None => {
            let _ = NODE.set(Mutex::new(new_node));
        }
    }
    start_tox_interop_if_enabled();
    p2plog_debug(format!("Mobile node started: peer_id={peer_id}"));
    Ok(peer_id)
}

#[cfg(not(feature = "tox"))]
const fn start_tox_interop_if_enabled() {}

#[cfg(feature = "tox")]
fn start_tox_interop_if_enabled() {
    match crate::interop::service::start_tox_service() {
        Ok(pk) => p2plog_debug(format!("Tox interop service started: {pk}")),
        Err(e) => p2plog_debug(format!("Tox interop service not started: {e}")),
    }
}

#[cfg(not(feature = "tox"))]
const fn stop_tox_interop_if_enabled() {}

#[cfg(feature = "tox")]
fn stop_tox_interop_if_enabled() {
    let _ = crate::interop::service::stop_tox_service();
}

/// Stop the p2p node (drops the swarm task).
#[flutter_rust_bridge::frb(ignore)]
pub fn stop_node() -> Result<(), String> {
    stop_tox_interop_if_enabled();
    if let Some(m) = NODE.get() {
        let mut node = lock_node_mutex(m);
        node.cmd_tx.take();
        node.event_broadcast.take();
        node.poll_receiver.take();
        // The swarm-handler task (and the swarm itself) lives on our runtime.
        // Shut it down so the old swarm stops listening and no longer keeps
        // routing/responding to traffic while the node is stopped; a fresh
        // runtime is created on the next start.
        if let Some(rt) = node.runtime.take() {
            rt.shutdown_background();
        }
        // Drop the connected-peer snapshot so a later restart doesn't attribute
        // broadcast sends to peers that only connected to the previous session.
        if let Ok(mut set) = CONNECTED_PEERS.lock() {
            *set = crate::connected::ConnectedTracker::new();
        }
        p2plog_debug("Mobile node stopped".to_string());
    }
    #[cfg(feature = "upnp")]
    crate::port_mapping_fallback::stop();
    crate::net_diag::reset();
    // Release DB lock so subsequent starts can acquire the same database
    crate::logging::p2plog_debug("[stop_node] releasing database lock".to_string());
    crate::db::release_db_lock();
    Ok(())
}

mod control;
pub use control::{command_sender, last_disconnection, poll_event, subscribe_events};

mod event_loop;
use event_loop::forward_swarm_events;
#[cfg(test)]
use event_loop::process_event_for_mobile;

// --- Mobile peer record with nicknames ---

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

mod peers;

/// Get all known peers from the database with nickname info.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_known_peers() -> Result<Vec<MobilePeerRecord>, String> {
    peers::get_known_peers()
}

/// Dial a peer by multiaddr (manual peer address entry, US-053).
///
/// # Errors
/// Returns an error if the address is invalid or the node is not running.
#[flutter_rust_bridge::frb(ignore)]
pub fn dial_peer(address: String) -> Result<(), String> {
    peers::dial_peer(address)
}

/// Look up a peer through the public DHT by its canonical `PeerId`.
///
/// # Errors
/// Returns an error for an invalid/blocklisted ID or when the node is not
/// running.
#[flutter_rust_bridge::frb(ignore)]
pub fn lookup_peer(peer_id: String) -> Result<(), String> {
    peers::lookup_peer(&peer_id)
}

/// Drop the live connection to a peer (blocklist toggle, US-054).
#[flutter_rust_bridge::frb(ignore)]
pub fn disconnect_peer(peer_id: &str) {
    peers::disconnect_peer(peer_id);
}

mod messages_io;
mod search;

pub use search::search_chat_messages;

/// [`save_outgoing_broadcast`] with a pre-stored attachment (files lane §12).
pub(crate) fn save_outgoing_broadcast_attached(
    content: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    messages_io::save_outgoing_broadcast_attached(content, attachment, reply_to)
}

/// [`save_outgoing_dm`] with a pre-stored attachment (files lane §12).
pub(crate) fn save_outgoing_dm_attached(
    peer_id: String,
    content: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    messages_io::save_outgoing_dm_attached(peer_id, content, attachment, reply_to)
}

/// Load broadcast messages (newest-first from DB, reversed to chronological).
#[flutter_rust_bridge::frb(ignore)]
pub fn load_broadcast_messages(limit: i64) -> Result<Vec<ChatMessage>, String> {
    messages_io::load_broadcast_messages(limit)
}

/// Load DM history with a specific peer (already oldest-first in DB).
#[flutter_rust_bridge::frb(ignore)]
pub fn load_dm_messages(peer_id: String, limit: i64) -> Result<Vec<ChatMessage>, String> {
    messages_io::load_dm_messages(&peer_id, limit)
}

/// Save an outgoing broadcast message, persist to DB, and send via swarm.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_outgoing_broadcast(
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    messages_io::save_outgoing_broadcast(content, attachment_path, reply_to)
}

/// Save an outgoing DM, persist to DB, and send via swarm.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_outgoing_dm(
    peer_id: String,
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    messages_io::save_outgoing_dm(peer_id, content, attachment_path, reply_to)
}

/// Fields for persisting one incoming broadcast or DM (internal; the FRB
/// wrapper in [`crate::api`] takes the same values as separate named args so
/// Dart keeps its generated signature).
pub struct IncomingMessageData {
    /// Message body (may be empty for an attachment-only message).
    pub content: String,
    /// Sender peer id.
    pub peer_id: String,
    /// `true` for a DM, `false` for a broadcast.
    pub is_direct: bool,
    /// Announced sender nickname, if any.
    pub nickname: Option<String>,
    /// Live round-trip time decoration (never persisted).
    pub latency: Option<String>,
    /// Stable message id (reply/receipt correlation).
    pub msg_id: Option<String>,
    /// Immutable reply snapshot (US-006).
    pub reply_to: Option<crate::ReplyRef>,
    /// File descriptor from the live event (files lane §12); persisted so a
    /// reloaded row still renders the chip.
    pub attachment: Option<crate::files::MessageAttachment>,
    /// Whether the DM arrived sealed (US-042); persisted.
    pub encrypted: bool,
}

mod incoming;

/// Save an incoming message (broadcast or DM) to the database.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_incoming_message(data: IncomingMessageData) -> Result<ChatMessage, String> {
    incoming::save_incoming_message(data)
}

#[flutter_rust_bridge::frb(ignore)]
mod interactions;
pub use interactions::{
    accept_device_binding, get_reactions, respond_friend_request, send_call_media,
    send_call_signal, send_device_binding_intro, send_friend_request, send_group_seen_receipt,
    send_seen_receipt, send_typing, set_call_media_mute, start_call, start_call_media,
    stop_call_media, toggle_reaction,
};

#[flutter_rust_bridge::frb(ignore)]
mod groups;
pub(crate) use groups::save_outgoing_group_attached;
pub use groups::{
    accept_group_invite, create_group, delete_group, list_groups, load_group_messages,
    save_outgoing_group,
};

/// A saved group shown in the group list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileGroup {
    /// Stable group topic identifier.
    pub group_id: String,
    /// Human-readable group name.
    pub display_name: String,
    /// Number of members recorded for this group.
    pub member_count: i64,
    /// True for a private (invite-only) group.
    pub is_private: bool,
}

/// One message in a group's persisted history.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileGroupMessage {
    /// Database row ID.
    pub id: i32,
    /// Message body, or the canonical file chip for an attachment-only row.
    pub content: String,
    /// Peer ID of the sender, when recorded.
    pub peer_id: Option<String>,
    /// True for a message we sent.
    pub sent: bool,
    /// True once any member acknowledged this (outgoing) message (kind-3
    /// delivery or kind-4 read receipt); history loaders fill it in one
    /// batched query.
    pub confirmed: bool,
    /// True when the body was edited locally after sending (US-005). Device-only,
    /// filled from the row's `edited_at` marker on history loads.
    pub edited: bool,
    /// Stable wire ID used for deduplication, if the sender supplied one.
    pub msg_id: Option<String>,
    /// Immutable reply snapshot (US-006); `None` for an ordinary message.
    pub reply_to: Option<crate::ReplyRef>,
    /// Send time as `HH:MM`, if recorded.
    pub sent_at: Option<String>,
    /// Time the row was stored, formatted for display.
    pub created_at: String,
    /// Display label for the sender, when the nickname is known.
    pub sender_nickname: Option<String>,
    /// Attachment descriptor, if the message carries a file.
    pub attachment: Option<MobileAttachment>,
    /// Aggregated reactions on this message (US-008). Empty on a freshly sent
    /// row; history loaders fill it in one batched query.
    pub reactions: Vec<crate::reactions::ReactionSummary>,
}

/// Absolute on-disk path for a received attachment's blob (files lane §12).
///
/// The blob may not exist yet if the pull hasn't finished (`file_id` from an
/// inbound descriptor); the sender's blob lands here once the swarm handler
/// completes the chunk transfer. Dart uses this to open/save the file.
///
/// # Errors
/// Returns an error if the store directory cannot be created.
pub fn attachment_file_path(file_id: &str) -> Result<String, String> {
    crate::files::store_path_for(file_id)
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}

// --- JSON types for FRB ---

/// A swarm event flattened into JSON for the Flutter event stream.
///
/// Only the fields relevant to the event's `event_type` are populated; the
/// rest stay `None` (the constructors all start from `default_event`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwarmEventJson {
    /// Event kind, e.g. `dm`, `broadcast`, `receipt`, `call_*`.
    pub event_type: String,
    /// Peer the event concerns, when applicable.
    pub peer_id: Option<String>,
    /// Event-specific payload (group name, user ID, call ID, NAT status…).
    pub content: Option<String>,
    /// Canonical last-connection snapshot for a disconnect event. Rust mints
    /// the timestamp at close time and resolves the label, so no frontend
    /// assembles its own clock or petname.
    pub last_connection: Option<crate::connected::LastConnection>,
    /// Round-trip time of a live message, in canonical display form.
    pub latency: Option<String>,
    /// Nickname announced by the peer, when applicable.
    pub nickname: Option<String>,
    /// Message ID of a receipt or delivered message, when applicable.
    pub msg_id: Option<String>,
    /// Id of a signed friend request / lookup result, when applicable.
    pub request_id: Option<String>,
    /// Account hint on a friend-request event; the Rust notice carries the trust label.
    pub user_id: Option<String>,
    /// Immutable reply snapshot on a live chat event (US-006).
    pub reply_to: Option<crate::ReplyRef>,
    /// File descriptor carried by a live broadcast/DM (files lane §12), Rust-built
    /// and re-posted verbatim when the frontend persists the message.
    pub attachment: Option<MobileAttachment>,
    /// True when a live DM arrived sealed end to end (US-042).
    pub encrypted: bool,
    /// Multiaddr of a listen/external-address/discovery event.
    pub address: Option<String>,
    /// Group topic of a group message/invite event.
    pub group_id: Option<String>,
    /// Raw device public key of a device-binding intro.
    pub device_pubkey: Option<Vec<u8>>,
    /// Decoded 16 kHz mono PCM from a `call_media` event (calls lane, US-044).
    pub audio: Option<Vec<i16>>,
    /// Notification built in Rust for incoming messages (US-027/US-028).
    /// `None` when both channels are off or the event is not a user message.
    pub notification: Option<crate::notifications::Notification>,
    /// Rust-rendered "last event" line for share-lane events. The frontends
    /// show it verbatim so both use the same wording.
    pub notice: Option<String>,
    /// Typed advertisement on a `share_offered` event. Rust builds it so no
    /// frontend re-parses a JSON string; web serialization goes through the
    /// canonical camelCase view.
    #[serde(serialize_with = "SerializeShareOffer::serialize_offer")]
    pub share_offer: Option<crate::shares::ShareOffer>,
}

/// Serde bridge for the event's typed offer. Serde hands `serialize_with`
/// helpers a reference to the whole field (`&Option<ShareOffer>`); a trait
/// method keeps that shape without tripping clippy's `ref_option` lint.
/// Delegating to [`crate::shares_json::ShareOfferJson`] keeps web JSON camelCase
/// while the domain type stays `snake_case` for the p2p wire and DB.
trait SerializeShareOffer {
    fn serialize_offer<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error>;
}

impl SerializeShareOffer for Option<crate::shares::ShareOffer> {
    fn serialize_offer<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Some(offer) => crate::shares_json::ShareOfferJson::from(offer).serialize(serializer),
            None => serializer.serialize_none(),
        }
    }
}

/// Queue a command on the running node. Kept crate-visible: FRB exposes the
/// typed wrappers in `api`, never this transport detail.
pub(crate) fn queue_swarm_command(cmd: SwarmCommand) -> Result<(), String> {
    if !blocking_send_cmd(cmd) {
        return Err("failed to queue command: node not running".to_string());
    }
    Ok(())
}

/// Queue a share-lane command on the running node. Kept crate-visible: FRB
/// exposes the typed wrappers in `api`, never this transport detail.
pub(crate) fn queue_share_command(cmd: SwarmCommand) -> Result<(), String> {
    queue_swarm_command(cmd)
        .map_err(|_| "failed to queue share command: node not running".to_string())
}

#[cfg(test)]
#[path = "../tests/unit/unit_mobile_node.rs"]
mod tests;
