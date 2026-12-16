//! Flutter Rust Bridge API surface.
//!
//! This module defines the functions and types exposed to Dart via FRB.

use crate::mobile_api::{MobileContactRow, MobileDeviceInfo, MobileInitStatus, MobilePeerStatus};
use crate::mobile_node::{
    ChatMessage, MobileGroup, MobileGroupMessage, MobilePeerRecord, SwarmEventJson,
};

pub mod location;
pub use location::*;

/// Initialize the mobile database at the given path and return peer info.
///
/// # Errors
/// Returns an error if the database cannot be opened or initialized.
pub fn init_mobile_database(db_path: String) -> Result<MobileInitStatus, String> {
    crate::mobile_api::init_mobile_database(db_path)
}

/// Get current peer status (DB URL, peer ID, nickname).
///
/// # Errors
/// Returns an error if the status cannot be retrieved.
pub fn get_mobile_peer_status() -> Result<MobilePeerStatus, String> {
    crate::mobile_api::get_mobile_peer_status()
}

/// Live network diagnostics: interfaces (name/MAC/IPv4/IPv6), reachability,
/// relay reservations, and DHT connectivity/announcement state.
///
/// Both frontends poll this single snapshot; see [`crate::net_diag`].
#[must_use]
pub fn get_network_details() -> crate::net_diag::NetworkDetails {
    crate::mobile_api::get_network_details()
}

/// The gossipsub network topic shared by all frontends.
#[must_use]
pub fn chat_topic() -> String {
    crate::CHAT_TOPIC.to_string()
}

/// Resolve a peer display name using the Rust-owned nickname/petname/short-id
/// rule. Unknown peers are not persisted.
#[must_use]
pub fn peer_display_name_or_short(peer_id: &str) -> String {
    crate::nickname::get_peer_display_name_or_short(peer_id)
}

/// Number of cached public-DHT routing hints stored locally.
#[must_use]
pub fn get_dht_routing_cache_count() -> u32 {
    crate::mobile_api::get_dht_routing_cache_count()
}

/// Live ping-based connection quality for one peer (round-trip time, ping
/// successes/failures, loss fraction, canonical display labels).
///
/// Zeroed with `n/a` labels when the peer is not connected; both frontends
/// show the same Rust-formatted strings on the Peer Info page.
#[must_use]
pub fn get_peer_quality(peer_id: &str) -> crate::net_diag::PeerQuality {
    crate::mobile_api::get_peer_quality(peer_id)
}

/// The last connection to show when no peer is currently connected.
///
/// Rust resolves this session's last disconnect, or (after a restart) the
/// most recently seen known peer, including the display label and local
/// timestamp. Both frontends render the same struct.
#[must_use]
pub fn get_last_connection() -> Option<crate::connected::LastConnection> {
    crate::mobile_api::get_last_connection()
}

/// Persisted network peers (bootstrap + relay multiaddrs): the Settings-editable
/// replacement for the `P2P_BOOTSTRAP` / `P2P_RELAY` env vars.
///
/// Both frontends render the list; the node reads it once at start.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn list_network_peers() -> Result<Vec<crate::network_config::NetworkPeer>, String> {
    crate::network_config::list_network_peers().map_err(|e| e.to_string())
}

/// Add one persisted network peer (`kind` = `bootstrap` or `relay`).
///
/// The address is validated by parsing it back into a libp2p multiaddr; relay
/// entries must carry `/p2p/<peer-id>`. Adding an already-stored address is a
/// no-op that returns the existing row. Takes effect on the next node start.
///
/// # Errors
/// Returns a human-readable validation/persistence error.
pub fn add_network_peer(
    kind: &str,
    multiaddr: &str,
) -> Result<crate::network_config::NetworkPeer, String> {
    crate::network_config::add_network_peer(kind, multiaddr)
}

/// Remove the persisted network peer with `id`; true when a row was deleted.
///
/// # Errors
/// Returns an error if the database delete fails.
pub fn remove_network_peer(id: i32) -> Result<bool, String> {
    crate::network_config::remove_network_peer(id).map_err(|e| e.to_string())
}

/// Whether LAN-only mode is enabled (US-051).
///
/// LAN-only disables the DHT, relays and internet bootstrap; mDNS and direct
/// dials still work. Both frontends show this on Settings.
#[must_use]
pub fn get_lan_only() -> bool {
    crate::settings::lan_only()
}

/// Enable or disable LAN-only mode (US-051).
///
/// The change is persisted and applies on the **next node start** — the swarm's
/// discovery/relay wiring is fixed when the node is built.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_lan_only(enabled: bool) -> Result<(), String> {
    crate::settings::set_lan_only(enabled)
}

/// DHT/discovery mode (`off`, `public`, or `private`).
#[must_use]
pub fn get_dht_mode() -> String {
    crate::settings::dht_mode().as_str().to_string()
}

/// Persist the DHT/discovery mode (`off`, `public`, or `private`).
///
/// Applies on the **next node start**.
///
/// # Errors
/// Returns an error if the mode is invalid or the database write fails.
pub fn set_dht_mode(mode: &str) -> Result<(), String> {
    let mode =
        crate::settings::DhtMode::parse(mode).ok_or_else(|| format!("invalid DHT mode: {mode}"))?;
    crate::settings::set_dht_mode(mode)
}

/// Public-DHT discovery choice as a stable frontend label.
///
/// Returns `"unset"`, `"enabled"`, or `"disabled"`; `unset` means the first-run
/// consent prompt is still pending. The value is read at node start only.
#[must_use]
pub fn get_public_dht_choice() -> String {
    crate::settings::public_dht_choice().as_str().to_owned()
}

/// Persist the public-DHT discovery choice.
///
/// The change applies on the **next node start** — the swarm's bootstrap and
/// address wiring is fixed when the node is built.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_public_dht_enabled(enabled: bool) -> Result<(), String> {
    crate::settings::set_public_dht_enabled(enabled)
}

/// Explicit IP allow-list for public-DHT announcements.
///
/// An empty list means "any available" and is the default.
#[must_use]
pub fn get_public_dht_addresses() -> Vec<String> {
    crate::settings::public_dht_addresses()
}

/// Validate and persist the public-DHT address allow-list.
///
/// An empty list restores "any available". Applies on the **next node start**.
///
/// # Errors
/// Returns an error if an entry is not an IP address or the database write
/// fails.
pub fn set_public_dht_addresses(addresses: Vec<String>) -> Result<(), String> {
    crate::settings::set_public_dht_addresses(addresses)
}

/// Resolved theme snapshot for the active palette (US-025/US-026).
///
/// Carries the accent swatch list so a frontend renders exactly the options
/// Rust accepts — no colour values or valid names are duplicated in Dart.
#[must_use]
pub fn get_theme() -> crate::theme::AppTheme {
    crate::theme::current()
}

/// Persist the dark/light + accent theme choice (US-025/US-026).
///
/// The accent name is validated before any write; an unknown colour is an
/// error rather than a silently ignored value.
///
/// # Errors
/// Returns an error for an unknown accent name or a failed database write.
pub fn set_theme(dark: bool, accent_name: &str) -> Result<(), String> {
    crate::theme::set(dark, accent_name)
}

/// Current notification delivery channels (US-027/US-028).
#[must_use]
pub fn get_notification_settings() -> crate::notifications::NotificationSettings {
    crate::notifications::settings()
}

/// Persist the notification sound + desktop channels (US-027/US-028).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_notification_settings(sound: bool, desktop: bool) -> Result<(), String> {
    crate::notifications::set_settings(sound, desktop)
}

/// Start the p2p node: init DB, build swarm, begin listening.
///
/// # Errors
/// Returns an error if the node fails to start.
pub fn start_node(db_path: String) -> Result<String, String> {
    crate::mobile_node::start_node(db_path)
}

/// Start the p2p node with automatic DB selection (lock-based, same as TUI).
/// Scans CWD for unlocked .db files, picks the first one, or creates a new one.
///
/// # Errors
/// Returns an error if the node fails to start.
pub fn start_node_auto() -> Result<String, String> {
    crate::mobile_node::start_node_auto()
}

/// Stop the p2p node.
///
/// # Errors
/// Returns an error if the node fails to stop.
pub fn stop_node() -> Result<(), String> {
    crate::mobile_node::stop_node()
}

/// Get all stored TUI log messages (for Log tab display).
#[must_use]
pub fn get_logs() -> Vec<String> {
    crate::logging::get_tui_logs()
}

/// Clear the in-memory TUI log buffer (Log tab "Clear" action).
pub fn clear_logs() {
    crate::logging::clear_tui_logs();
}

/// Poll the next swarm event (non-blocking).
///
/// # Errors
/// Returns an error if polling the swarm event fails.
pub fn poll_event() -> Result<Option<SwarmEventJson>, String> {
    crate::mobile_node::poll_event()
}

/// Get all known peers with nicknames.
///
/// This is retained as the home of the generated [`MobilePeerRecord`] Dart
/// type; Flutter's peer table prefers the single round trip
/// [`crate::mobile_api::get_peers_with_stats`].
///
/// # Errors
/// Returns an error if the peers cannot be loaded.
pub fn get_known_peers() -> Result<Vec<MobilePeerRecord>, String> {
    crate::mobile_node::get_known_peers()
}

// --- Message history ---

/// Load broadcast chat messages (chronological order).
///
/// # Errors
/// Returns an error if the messages cannot be loaded.
pub fn load_broadcast_messages(limit: i64) -> Result<Vec<ChatMessage>, String> {
    crate::mobile_node::load_broadcast_messages(limit)
}

/// Load DM history with a specific peer (chronological order).
///
/// # Errors
/// Returns an error if the messages cannot be loaded.
pub fn load_dm_messages(peer_id: String, limit: i64) -> Result<Vec<ChatMessage>, String> {
    crate::mobile_node::load_dm_messages(peer_id, limit)
}

/// Count unread broadcasts for the "N new" badge.
///
/// The marker lives in Rust `app_settings` so TUI, Flutter and web agree after
/// a restart; an install that never viewed reports zero.
#[must_use]
pub fn get_broadcast_unread_count() -> i32 {
    i32::try_from(crate::messages::broadcast_unread_count()).unwrap_or(i32::MAX)
}

/// Persist that every broadcast currently in history has been viewed.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn mark_broadcast_viewed() -> Result<(), String> {
    crate::messages::mark_broadcast_viewed()
}

/// Locally hide one sent message (broadcast, DM, or group message).
///
/// Writes a tombstone only when the row was sent by us and is not already
/// hidden; incoming rows are never deletable. Nothing leaves this device:
/// `is_group` just picks which local table to stamp. History loaders and
/// group backfill skip tombstones, while the group watermark still includes
/// them so peers do not resend the row.
///
/// # Errors
/// Returns an error if the database write fails or no deletable sent row with
/// that id exists.
pub fn delete_message(message_id: i32, is_group: bool) -> Result<(), String> {
    let changed = if is_group {
        crate::groups::mark_group_message_deleted(message_id)?
    } else {
        crate::messages::mark_message_deleted(message_id)?
    };
    if changed {
        Ok(())
    } else {
        Err(format!("no deletable sent message with id {message_id}"))
    }
}

/// Locally replace the body of one sent message (broadcast, DM, or group).
///
/// Only a sent, non-deleted row is editable; incoming rows keep their copy.
/// The new body must contain non-whitespace text. This is device-only: no edit
/// is sent over the swarm, so peers still see the original message. `is_group`
/// just picks which local table to update.
///
/// # Errors
/// Returns an error if the body is blank, the database write fails, or no
/// editable sent row with that id exists.
pub fn edit_message(message_id: i32, is_group: bool, content: &str) -> Result<(), String> {
    if content.trim().is_empty() {
        return Err("message body cannot be empty".to_string());
    }
    let changed = if is_group {
        crate::groups::edit_group_message(message_id, content)?
    } else {
        crate::messages::edit_message(message_id, content)?
    };
    if changed {
        Ok(())
    } else {
        Err(format!("no editable sent message with id {message_id}"))
    }
}

/// Save an outgoing broadcast message to DB and send via swarm.
/// `attachment_path`, when present, is stored content-addressedly (files lane
/// §12) and sent as an attachment descriptor on the message.
///
/// # Errors
/// Returns an error if the message cannot be saved, sent, or the attachment
/// stored/read.
pub fn save_outgoing_broadcast(
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    crate::mobile_node::save_outgoing_broadcast(content, attachment_path, reply_to)
}

/// Save an outgoing DM to DB and send via swarm. `attachment_path`, when
/// present, is stored content-addressedly (files lane §12) and sent as an
/// attachment descriptor on the message.
///
/// # Errors
/// Returns an error if the message cannot be saved, sent, or the attachment
/// stored/read.
pub fn save_outgoing_dm(
    peer_id: String,
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    crate::mobile_node::save_outgoing_dm(peer_id, content, attachment_path, reply_to)
}

/// Fields for persisting one incoming broadcast or DM.
///
/// FRB 2.13 emits one Dart named argument per Rust parameter, so grouping the
/// values into a struct keeps both this signature and the generated Dart call
/// small. The web transport keeps its flat JSON shape; only the FRB adapter
/// builds this struct.
#[derive(Debug, Clone)]
pub struct SaveIncomingMessageParams {
    /// Message body (may be empty for an attachment-only message).
    pub content: String,
    /// Sender peer id.
    pub peer_id: String,
    /// `true` for a DM, `false` for a broadcast.
    pub is_direct: bool,
    /// Announced sender nickname, if any.
    pub nickname: Option<String>,
    /// Live round-trip decoration (never persisted).
    pub latency: Option<String>,
    /// Stable wire message id (reply/receipt correlation).
    pub msg_id: Option<String>,
    /// Immutable reply snapshot (US-006).
    pub reply_to: Option<crate::ReplyRef>,
    /// Rust-built file descriptor from the live event (files lane §12).
    pub attachment: Option<crate::mobile_node::MobileAttachment>,
    /// Whether the DM arrived sealed end to end (US-042).
    pub encrypted: bool,
}

/// Save an incoming message (broadcast or DM) to the database.
///
/// `latency` is the live event's measured round-trip time; it only decorates
/// the returned message (never persisted), mirroring the TUI. `encrypted`
/// records that the DM arrived sealed (US-042) so the flag survives a reload.
///
/// # Errors
/// Returns an error if the message cannot be saved.
pub fn save_incoming_message(params: SaveIncomingMessageParams) -> Result<ChatMessage, String> {
    let SaveIncomingMessageParams {
        content,
        peer_id,
        is_direct,
        nickname,
        latency,
        msg_id,
        reply_to,
        attachment,
        encrypted,
    } = params;
    crate::mobile_node::save_incoming_message(crate::mobile_node::IncomingMessageData {
        content,
        peer_id,
        is_direct,
        nickname,
        latency,
        msg_id,
        reply_to,
        attachment: attachment.map(crate::files::MessageAttachment::from),
        encrypted,
    })
}

/// Dial a peer by multiaddr (manual peer address entry, US-053).
///
/// # Errors
/// Returns an error if the address is invalid or the node is not running.
pub fn dial_peer(address: String) -> Result<(), String> {
    crate::mobile_node::dial_peer(address)
}

/// Look up a peer by public `PeerId` through Kademlia peer routing.
///
/// The canonical dial address and any error arrive as a `peer_lookup_result`
/// event; nothing is persisted until the user explicitly adds the peer.
///
/// # Errors
/// Returns an error if the ID is invalid/blocklisted or the node is not running.
pub fn lookup_peer(peer_id: String) -> Result<(), String> {
    crate::mobile_node::lookup_peer(peer_id)
}

/// Candidate dialable addresses for a direct-address invite, normalized to
/// carry `/p2p/<local-peer-id>`.
#[must_use]
pub fn direct_invite_candidates() -> Vec<String> {
    crate::direct_invite::candidate_addresses()
}

/// Generate a signed, time-limited direct-address invite (no DHT).
///
/// `addresses` are user-selected candidates; they are normalized and must name
/// this install's peer. `validity_secs` is clamped to the allowed window.
///
/// # Errors
/// Returns an error if the local identity cannot be loaded, addresses are
/// invalid, or signing fails.
pub fn generate_direct_invite(
    addresses: &[String],
    validity_secs: u64,
) -> Result<crate::direct_invite::DirectInviteSummary, String> {
    crate::direct_invite::generate(addresses, validity_secs).map_err(|e| e.to_string())
}

/// Verify a direct-address invite and dial its addresses.
///
/// This never persists a contact and never sends a friend request. After
/// connecting, the user may send the normal signed friend request.
///
/// # Errors
/// Returns an error for malformed/tampered/expired/blocked invites, or if the
/// node is not running.
pub fn accept_direct_invite(
    invite: &str,
) -> Result<crate::direct_invite::DirectInviteAcceptResult, String> {
    crate::direct_invite::accept(invite)
}

// --- Peer blocklist / mute (US-054) ---

/// Whether a peer is muted. A blocked peer is ignored at the swarm boundary:
/// its traffic is dropped, it is never dialed, and an incoming connection is
/// refused — not merely hidden in the UI.
#[must_use]
pub fn is_peer_blocked(peer_id: &str) -> bool {
    crate::blocklist::is_blocked(peer_id)
}

/// Block one peer; `true` when it was not already blocked.
///
/// # Errors
/// Returns a human-readable error when the peer id does not parse or the
/// database write fails.
pub fn block_peer(peer_id: &str) -> Result<bool, String> {
    let changed = crate::blocklist::block_peer(peer_id)?;
    // Close any live connection: the swarm boundary refuses new ones, but this
    // one predates the block.
    crate::mobile_node::disconnect_peer(peer_id);
    Ok(changed)
}

/// Unblock one peer; `true` when a row was removed.
///
/// # Errors
/// Returns a human-readable error when the peer id does not parse or the
/// database delete fails.
pub fn unblock_peer(peer_id: &str) -> Result<bool, String> {
    crate::blocklist::unblock_peer(peer_id)
}

/// All blocked peer ids, oldest first.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn list_blocked_peers() -> Result<Vec<String>, String> {
    crate::blocklist::list_blocked_peers().map_err(|e| e.to_string())
}

// --- Groups ---

/// Create (or join) a public group by name and subscribe to its topic.
///
/// # Errors
/// Returns an error if the group cannot be created.
pub fn create_group(name: &str) -> Result<MobileGroup, String> {
    crate::mobile_node::create_group(name)
}

/// List all known groups with their member counts.
///
/// # Errors
/// Returns an error if the groups cannot be loaded.
pub fn list_groups() -> Result<Vec<MobileGroup>, String> {
    crate::mobile_node::list_groups()
}

/// Load a group's message history (chronological order).
///
/// # Errors
/// Returns an error if the messages cannot be loaded.
pub fn load_group_messages(
    group_id: String,
    limit: i64,
) -> Result<Vec<MobileGroupMessage>, String> {
    crate::mobile_node::load_group_messages(group_id, limit)
}

/// Save an outgoing group message to DB and publish via swarm.
/// `attachment_path`, when present, is stored content-addressedly (files lane
/// §12) and sent as an attachment descriptor on the message.
///
/// # Errors
/// Returns an error if the message cannot be saved, sent, or the attachment
/// stored/read.
pub fn save_outgoing_group(
    group_id: String,
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<MobileGroupMessage, String> {
    crate::mobile_node::save_outgoing_group(group_id, content, attachment_path, reply_to)
}

/// Accept a pending group invite: materialize the group locally, persist
/// membership, and subscribe to the group's topic so the swarm starts receiving
/// its traffic.
///
/// # Errors
/// Returns an error if the group row cannot be materialized/loaded.
pub fn accept_group_invite(group_id: String) -> Result<MobileGroup, String> {
    crate::mobile_node::accept_group_invite(group_id)
}

/// Leave a group: delete the local rows (messages, membership, the group
/// itself) and unsubscribe from its gossipsub topic. Local-only — public
/// groups have no server-side membership to notify.
///
/// # Errors
/// Returns an error if the group rows cannot be deleted.
pub fn delete_group(group_id: String) -> Result<(), String> {
    crate::mobile_node::delete_group(group_id)
}

/// Canonical error text shown when creating a group fails.
#[must_use]
pub fn group_create_failed_notice(err: &str) -> String {
    crate::fmt::group_create_failed_notice(err)
}

/// Canonical confirmation text shown after a group invite is accepted.
#[must_use]
pub fn group_joined_notice(display_name: &str) -> String {
    crate::fmt::group_joined_notice(display_name)
}

/// Canonical error text shown when a group invite cannot be accepted.
#[must_use]
pub fn group_invite_failed_notice(err: &str) -> String {
    crate::fmt::group_invite_failed_notice(err)
}

/// Canonical error text shown when a direct invite cannot be generated.
#[must_use]
pub fn direct_invite_generate_failed_notice(error: &str) -> String {
    crate::fmt::direct_invite_generate_failed_notice(error)
}

/// Canonical error text shown when a location track cannot be loaded.
#[must_use]
pub fn location_track_load_failed_notice(peer_id: &str, error: &str) -> String {
    crate::fmt::location_track_load_failed_notice(peer_id, error)
}

/// Canonical error text shown when a location track cannot be exported.
#[must_use]
pub fn location_track_export_failed_notice(error: &str) -> String {
    crate::fmt::location_track_export_failed_notice(error)
}

/// Canonical error text shown when notification settings cannot be saved.
#[must_use]
pub fn settings_notification_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_notification_not_saved_notice(error)
}

/// Canonical error text shown when the DHT mode cannot be saved.
#[must_use]
pub fn settings_dht_mode_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_dht_mode_not_saved_notice(error)
}

/// Canonical error text shown when public DHT addresses cannot be saved.
#[must_use]
pub fn settings_dht_addresses_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_dht_addresses_not_saved_notice(error)
}

/// Canonical error text shown when the theme cannot be saved.
#[must_use]
pub fn settings_theme_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_theme_not_saved_notice(error)
}

/// Canonical notice shown after a network peer was saved.
#[must_use]
pub fn network_peer_saved_notice() -> String {
    crate::fmt::network_peer_saved_notice().to_owned()
}

/// Canonical error text shown when a network peer cannot be saved.
#[must_use]
pub fn network_peer_not_saved_notice(error: &str) -> String {
    crate::fmt::network_peer_not_saved_notice(error)
}

/// Canonical error text shown when a network peer cannot be removed.
#[must_use]
pub fn network_peer_not_removed_notice(error: &str) -> String {
    crate::fmt::network_peer_not_removed_notice(error)
}

/// Canonical notice shown while a manual dial starts.
#[must_use]
pub fn dialing_peer_notice(address: &str) -> String {
    crate::fmt::dialing_peer_notice(address)
}

/// Canonical error text shown when a manual dial fails.
#[must_use]
pub fn dial_peer_failed_notice(address: &str, error: &str) -> String {
    crate::fmt::dial_peer_failed_notice(address, error)
}

/// Canonical error text shown when location settings cannot be loaded.
#[must_use]
pub fn location_settings_load_failed_notice(error: &str) -> String {
    crate::fmt::location_settings_load_failed_notice(error)
}

/// Canonical error text shown when location sharing cannot be started.
#[must_use]
pub fn location_share_failed_notice(error: &str) -> String {
    crate::fmt::location_share_failed_notice(error)
}

/// Canonical error text shown when location sharing cannot be stopped.
#[must_use]
pub fn location_share_stop_failed_notice(error: &str) -> String {
    crate::fmt::location_share_stop_failed_notice(error)
}

/// Canonical notice shown after a friend request was sent.
#[must_use]
pub fn friend_request_sent_notice(peer_id: &str) -> String {
    crate::fmt::friend_request_sent_notice(peer_id)
}

/// Canonical error text shown when sending a friend request fails.
#[must_use]
pub fn friend_request_send_failed_notice(error: &str) -> String {
    crate::fmt::friend_request_send_failed_notice(error)
}

/// Canonical notice shown when a peer ID lookup starts.
#[must_use]
pub fn peer_lookup_started_notice(peer_id: &str) -> String {
    crate::fmt::peer_lookup_started_notice(peer_id)
}

/// Canonical error text shown when a peer ID lookup fails.
#[must_use]
pub fn peer_lookup_failed_notice(error: &str) -> String {
    crate::fmt::peer_lookup_failed_notice(error)
}

/// Canonical notice shown when a peer lookup has no peer ID.
#[must_use]
pub fn enter_peer_id_to_lookup_notice() -> String {
    crate::fmt::enter_peer_id_to_lookup_notice().to_owned()
}

/// Canonical confirmation text shown after leaving a group locally.
#[must_use]
pub fn group_left_notice(display_name: &str) -> String {
    crate::fmt::group_left_notice(display_name)
}

/// Canonical error text shown when leaving a group fails.
#[must_use]
pub fn group_leave_failed_notice(err: &str) -> String {
    crate::fmt::group_leave_failed_notice(err)
}

/// Canonical validation notice shown when a message body is empty.
#[must_use]
pub fn message_body_empty_notice() -> String {
    crate::fmt::message_body_empty_notice().to_owned()
}

/// Canonical error text shown when sending a direct message fails.
#[must_use]
pub fn dm_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_send_failed_notice(err)
}

/// Canonical error text shown when sending a group message fails.
#[must_use]
pub fn group_send_failed_notice(err: &str) -> String {
    crate::fmt::group_send_failed_notice(err)
}

/// Canonical error text shown when sending a group attachment fails.
#[must_use]
pub fn group_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::group_attachment_send_failed_notice(err)
}

/// Canonical error text shown when sending a direct-message attachment fails.
#[must_use]
pub fn dm_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_attachment_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast fails.
#[must_use]
pub fn broadcast_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast attachment fails.
#[must_use]
pub fn broadcast_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_attachment_send_failed_notice(err)
}

/// Canonical error text shown when starting a call fails.
#[must_use]
pub fn call_start_failed_notice(err: &str) -> String {
    crate::fmt::call_start_failed_notice(err)
}

/// Canonical error text shown when sending a device-binding intro fails.
#[must_use]
pub fn device_intro_send_failed_notice(err: &str) -> String {
    crate::fmt::device_intro_send_failed_notice(err)
}

/// Canonical notice shown when a device-binding intro was sent.
#[must_use]
pub fn device_intro_sent_notice(label: &str) -> String {
    crate::fmt::device_intro_sent_notice(label)
}

/// Canonical error text shown when editing a message fails.
#[must_use]
pub fn message_edit_failed_notice(err: &str) -> String {
    crate::fmt::message_edit_failed_notice(err)
}

/// Canonical error text shown when deleting a message fails.
#[must_use]
pub fn message_delete_failed_notice(err: &str) -> String {
    crate::fmt::message_delete_failed_notice(err)
}

/// Canonical error text shown when deleting a local share fails.
#[must_use]
pub fn share_delete_failed_notice(err: &str) -> String {
    crate::fmt::share_delete_failed_notice(err)
}

/// Canonical notice shown after a local share was deleted.
#[must_use]
pub fn share_deleted_notice(name: &str) -> String {
    crate::fmt::share_deleted_notice(name)
}

/// Canonical error text shown when creating a local share fails.
#[must_use]
pub fn share_create_failed_notice(err: &str) -> String {
    crate::fmt::share_create_failed_notice(err)
}

/// Canonical notice shown after a local share was created.
#[must_use]
pub fn share_created_notice(name: &str) -> String {
    crate::fmt::share_created_notice(name)
}

/// Canonical error text shown when binding a share folder fails.
#[must_use]
pub fn share_bind_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_bind_folder_failed_notice(err)
}

/// Canonical error text shown when clearing a share folder binding fails.
#[must_use]
pub fn share_clear_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_clear_folder_failed_notice(err)
}

/// Canonical error text shown when snapshotting a share folder fails.
#[must_use]
pub fn share_snapshot_failed_notice(err: &str) -> String {
    crate::fmt::share_snapshot_failed_notice(err)
}

/// Canonical error text shown when adding files to a share fails.
#[must_use]
pub fn share_add_files_failed_notice(err: &str) -> String {
    crate::fmt::share_add_files_failed_notice(err)
}

/// Canonical notice shown when a share snapshot is requested before a folder is bound.
#[must_use]
pub fn share_bind_folder_required_notice() -> String {
    crate::fmt::share_bind_folder_required_notice().to_owned()
}

/// Canonical notice shown when a web upload has no bytes.
#[must_use]
pub fn share_upload_no_bytes_notice() -> String {
    crate::fmt::share_upload_no_bytes_notice().to_owned()
}

/// Canonical error text shown when picking a folder for a share fails.
#[must_use]
pub fn share_pick_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_pick_folder_failed_notice(err)
}

/// Canonical error text shown when picking files for a share fails.
#[must_use]
pub fn share_pick_files_failed_notice(err: &str) -> String {
    crate::fmt::share_pick_files_failed_notice(err)
}

/// Canonical error text shown when uploading a file to a share fails.
#[must_use]
pub fn share_upload_file_failed_notice(err: &str) -> String {
    crate::fmt::share_upload_file_failed_notice(err)
}

/// Canonical error text shown when publishing a share revision fails.
#[must_use]
pub fn share_publish_failed_notice(err: &str) -> String {
    crate::fmt::share_publish_failed_notice(err)
}

/// Canonical notice shown when publishing the initial share revision is requested.
#[must_use]
pub fn share_initial_revision_no_previous_notice() -> String {
    crate::fmt::share_initial_revision_no_previous_notice().to_owned()
}

/// Canonical notice shown when a share publish needs a manifest to be refreshed.
#[must_use]
pub fn share_manifest_refresh_required_notice() -> String {
    crate::fmt::share_manifest_refresh_required_notice().to_owned()
}

/// Canonical notice shown when a share publish needs a connected peer.
#[must_use]
pub fn share_publish_peer_required_notice() -> String {
    crate::fmt::share_publish_peer_required_notice().to_owned()
}

/// Canonical notice shown when a share rename needs a connected peer.
#[must_use]
pub fn share_rename_peer_required_notice() -> String {
    crate::fmt::share_rename_peer_required_notice().to_owned()
}

/// Canonical notice shown after share visibility changes.
#[must_use]
pub fn share_visibility_notice(kind: &str, public_write: bool) -> String {
    crate::fmt::share_visibility_notice(kind, public_write)
}

/// Canonical notice shown after a share rename was submitted.
#[must_use]
pub fn share_rename_submitted_notice(old_path: &str, new_path: &str, peer_id: &str) -> String {
    crate::fmt::share_rename_submitted_notice(old_path, new_path, peer_id)
}

/// Canonical notice shown after a share snapshot revision was submitted.
#[must_use]
pub fn share_snapshot_submitted_notice(revision: u64, peer_id: &str) -> String {
    crate::fmt::share_snapshot_submitted_notice(revision, peer_id)
}

/// Canonical notice shown after a share deletion revision was submitted.
#[must_use]
pub fn share_deletion_submitted_notice(count: u64, peer_id: &str) -> String {
    crate::fmt::share_deletion_submitted_notice(
        usize::try_from(count).unwrap_or(usize::MAX),
        peer_id,
    )
}

/// Canonical notice shown after requesting a share manifest.
#[must_use]
pub fn share_manifest_requested_notice(peer_id: &str) -> String {
    crate::fmt::share_manifest_requested_notice(peer_id)
}

/// Canonical notice shown when requesting a share manifest fails.
#[must_use]
pub fn share_manifest_request_failed_notice(error: &str) -> String {
    crate::fmt::share_manifest_request_failed_notice(error)
}

/// Canonical notice shown after re-advertising a share.
#[must_use]
pub fn share_readvertised_notice(peer_id: &str) -> String {
    crate::fmt::share_readvertised_notice(peer_id)
}

/// Canonical notice shown when re-advertising a share fails.
#[must_use]
pub fn share_readvertise_failed_notice(error: &str) -> String {
    crate::fmt::share_readvertise_failed_notice(error)
}

/// Canonical notice shown when building a share offer fails.
#[must_use]
pub fn share_offer_build_failed_notice(error: &str) -> String {
    crate::fmt::share_offer_build_failed_notice(error)
}

/// Canonical notice shown after share discovery was requested from a peer.
#[must_use]
pub fn share_discovery_requested_notice(peer_id: &str) -> String {
    crate::fmt::share_discovery_requested_notice(peer_id)
}

/// Canonical notice shown when requesting a share list fails.
#[must_use]
pub fn share_discovery_request_failed_notice(error: &str) -> String {
    crate::fmt::share_discovery_request_failed_notice(error)
}

/// Canonical notice shown after accepting a discovered share offer.
#[must_use]
pub fn share_discovered_added_notice(name: &str, peer_id: &str) -> String {
    crate::fmt::share_discovered_added_notice(name, peer_id)
}

/// Canonical notice shown when accepting a discovered share offer fails.
#[must_use]
pub fn share_discovered_add_failed_notice(error: &str) -> String {
    crate::fmt::share_discovered_add_failed_notice(error)
}

/// Canonical error shown when changing share visibility fails.
#[must_use]
pub fn share_visibility_change_failed_notice(error: &str) -> String {
    crate::fmt::share_visibility_change_failed_notice(error)
}

/// Canonical error shown when adding or updating a share grant fails.
#[must_use]
pub fn share_grant_set_failed_notice(error: &str) -> String {
    crate::fmt::share_grant_set_failed_notice(error)
}

/// Canonical error shown when revoking a share grant fails.
#[must_use]
pub fn share_grant_revoke_failed_notice(user_id: &str, error: &str) -> String {
    crate::fmt::share_grant_revoke_failed_notice(user_id, error)
}

/// Canonical notice shown when a cached share manifest is stale for publishing.
#[must_use]
pub fn share_manifest_stale_for_publish_notice(share_id: &str) -> String {
    crate::fmt::share_manifest_stale_for_publish_notice(share_id)
}

/// Canonical notice shown when a share manifest has no entries to remove.
#[must_use]
pub fn share_manifest_empty_notice() -> String {
    crate::fmt::share_manifest_empty_notice().to_owned()
}

/// Canonical notice shown after a share revision was submitted for owner review.
#[must_use]
pub fn share_revision_submitted_notice(revision: u64) -> String {
    crate::fmt::share_revision_submitted_notice(revision)
}

/// Canonical hint shown when selecting manifest files to remove before publishing.
#[must_use]
pub fn share_publish_select_files_hint() -> String {
    crate::fmt::share_publish_select_files_hint().to_owned()
}

/// Placeholder shown when a chat has no messages yet.
#[must_use]
pub fn no_messages_yet_placeholder() -> String {
    crate::fmt::no_messages_yet_placeholder().to_owned()
}

/// Placeholder shown when the node/service is not running.
#[must_use]
pub fn service_not_running_placeholder() -> String {
    crate::fmt::service_not_running_placeholder().to_owned()
}

/// Short status label shown when the service is offline.
#[must_use]
pub fn offline_label() -> String {
    crate::fmt::offline_label().to_owned()
}

/// Placeholder shown when no file shares exist.
#[must_use]
pub fn no_shares_yet_placeholder() -> String {
    crate::fmt::no_shares_yet_placeholder().to_owned()
}

/// Label for the latest share-lane event.
#[must_use]
pub fn share_last_event_label(notice: &str) -> String {
    crate::fmt::share_last_event_label(notice)
}

/// Placeholder shown when a share has no manifest yet.
#[must_use]
pub fn no_share_manifest_placeholder() -> String {
    crate::fmt::no_share_manifest_placeholder().to_owned()
}

/// Placeholder shown when a share manifest has no entries.
#[must_use]
pub fn share_manifest_empty_placeholder() -> String {
    crate::fmt::share_manifest_empty_placeholder().to_owned()
}

/// Placeholder shown when a private share has no explicit grants.
#[must_use]
pub fn no_share_grants_placeholder() -> String {
    crate::fmt::no_share_grants_placeholder().to_owned()
}

/// Placeholder shown when share network actions have no connected peers.
#[must_use]
pub fn share_network_no_peers_placeholder() -> String {
    crate::fmt::share_network_no_peers_placeholder().to_owned()
}

/// Placeholder shown when share discovery has no connected peers.
#[must_use]
pub fn share_discovery_no_peers_placeholder() -> String {
    crate::fmt::share_discovery_no_peers_placeholder().to_owned()
}

/// Placeholder shown when no share offers were received yet.
#[must_use]
pub fn share_discovery_no_offers_placeholder() -> String {
    crate::fmt::share_discovery_no_offers_placeholder().to_owned()
}

/// Placeholder shown when a share has no local root bound on this device.
#[must_use]
pub fn share_local_root_not_bound() -> String {
    crate::fmt::share_local_root_not_bound().to_owned()
}

/// Neutral empty-shares hint for UIs without TUI keybindings.
#[must_use]
pub fn empty_shares_hint_neutral(has_discovered_offers: bool) -> String {
    crate::fmt::empty_shares_hint_neutral(has_discovered_offers).to_owned()
}

/// Placeholder shown when a DM conversation has no messages yet.
#[must_use]
pub fn no_dm_messages_placeholder() -> String {
    crate::fmt::no_dm_messages_placeholder().to_owned()
}

/// Placeholder shown when a group conversation has no messages yet.
#[must_use]
pub fn no_group_messages_placeholder() -> String {
    crate::fmt::no_group_messages_placeholder().to_owned()
}

/// Neutral unread-count label shared by frontends.
#[must_use]
pub fn unread_count_label(count: u32) -> Option<String> {
    crate::fmt::unread_count_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical notice shown when messages were copied to the clipboard.
#[must_use]
pub fn messages_copied_notice(count: u32) -> String {
    crate::fmt::messages_copied_notice(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical notice shown when logs were copied to the clipboard.
#[must_use]
pub fn logs_copied_notice() -> String {
    crate::fmt::logs_copied_notice().to_owned()
}

/// Canonical error text shown when copying logs fails.
#[must_use]
pub fn logs_copy_failed_notice() -> String {
    crate::fmt::logs_copy_failed_notice().to_owned()
}

/// Canonical error text shown when clearing logs fails.
#[must_use]
pub fn logs_clear_failed_notice() -> String {
    crate::fmt::logs_clear_failed_notice().to_owned()
}

/// Canonical error text shown when copying selected messages fails.
#[must_use]
pub fn messages_copy_failed_notice() -> String {
    crate::fmt::messages_copy_failed_notice().to_owned()
}

/// Canonical summary shown after deleting selected sent messages locally.
#[must_use]
pub fn message_delete_summary_notice(deleted: u32, failed: u32) -> String {
    crate::fmt::message_delete_summary_notice(deleted, failed)
}

/// Set the local user's nickname.
///
/// Validated against the canonical nickname rules ([`validate_nickname`]) just
/// like [`set_peer_local_nickname`], so every frontend accepts the same input.
///
/// # Errors
/// Returns an error if the nickname is invalid or cannot be persisted.
pub fn set_self_nickname(nickname: &str) -> Result<(), String> {
    let nickname = nickname.trim();
    if !validate_nickname(nickname) {
        return Err(format!("invalid nickname: {nickname}"));
    }
    crate::set_self_nickname(nickname).map_err(|e| e.to_string())
}

/// Set a per-peer local nickname (the name only this install shows for that
/// peer). Validated against the canonical nickname rules
/// ([`validate_nickname`]) so every frontend accepts the same input.
///
/// # Errors
/// Returns an error if the nickname is invalid or cannot be persisted.
pub fn set_peer_local_nickname(peer_id: &str, nickname: &str) -> Result<(), String> {
    let nickname = nickname.trim();
    if !crate::nickname::validate_nickname(nickname) {
        return Err(format!("invalid nickname: {nickname}"));
    }
    crate::nickname::set_peer_local_nickname(peer_id, nickname).map_err(|e| e.to_string())
}

/// Set the owner-side display name this install uses for a user contact.
///
/// The owner is derived in Rust from the local device binding; `None` clears
/// the override. Validation and upsert live in [`crate::identity`] so no
/// frontend can supply an owner or bypass the nickname rules.
///
/// # Errors
/// Returns an error if the local user is unavailable, the contact is unknown,
/// the nickname is invalid, or the write fails.
pub fn set_contact_nickname(
    contact_user_id: String,
    nickname: Option<String>,
) -> Result<(), String> {
    crate::identity::set_contact_nickname(contact_user_id, nickname).map_err(|e| e.to_string())
}

/// Validate a nickname before persisting it.
///
/// Single source of truth shared with the desktop/TUI path
/// ([`crate::nickname::validate_nickname`]). Exposed so the Flutter UI can
/// reject invalid input without re-implementing the rules in Dart.
#[must_use]
pub fn validate_nickname(nickname: &str) -> bool {
    crate::nickname::validate_nickname(nickname)
}

/// Validate a reaction token before the Flutter UI sends it.
///
/// Single source of truth shared with the TUI/TUI reaction editor
/// ([`crate::reactions::validate_emoji`]). Exposed so the Flutter "Custom…"
/// reaction dialog can reject empty or overlong tokens without re-implementing
/// the rules in Dart. [`toggle_reaction`] re-validates on write, so this
/// is purely an early, user-facing check.
#[must_use]
pub fn validate_emoji(emoji: &str) -> bool {
    crate::reactions::validate_emoji(emoji).is_ok()
}

/// Default reaction choices offered by the UI.
///
/// The list comes from [`crate::reactions::QUICK_REACTIONS`] so Flutter's menu
/// and the TUI's number shortcuts cannot drift; both still validate tokens
/// through the same Rust rule before writing anything.
#[must_use]
pub fn quick_reactions() -> Vec<String> {
    crate::reactions::quick_reactions()
}

/// Human-readable network-size class ("Small" / "Medium" / "Large") for a peer
/// count. Mirrors [`crate::network::NetworkSize`] so the Flutter UI doesn't
/// re-derive the thresholds in Dart.
#[must_use]
pub fn network_size_label(peer_count: i64) -> String {
    crate::network::network_size_label(peer_count)
}

// --- Location sharing ---

// --- Identity lane ---

/// Resolve this install's user ID from its stored identity and binding.
///
/// Returns `None` until this install's peer ID is bound into some user's
/// device-set ([`crate::generated::models_queryable::DeviceBinding`]).
///
/// # Errors
/// Returns an error if the local peer ID cannot be resolved or the DB lookup
/// fails.
pub fn get_my_user_id() -> Result<Option<String>, String> {
    crate::mobile_api::get_my_user_id()
}

/// Send a device-binding `intro` request to a peer over the swarm.
///
/// # Errors
/// Returns an error if the request cannot be queued.
pub fn send_device_binding_intro(peer_id: String) -> Result<(), String> {
    crate::mobile_node::send_device_binding_intro(peer_id)
}

/// Mint a signed claim binding `device_pubkey` at `peer_id` into this
/// install's user, persist the local binding, and send the claim to the device.
///
/// # Errors
/// Returns an error if this install has no user, the claim cannot be minted,
/// or the request cannot be queued.
pub fn accept_device_binding(peer_id: String, device_pubkey: Vec<u8>) -> Result<(), String> {
    // FFI boundary: FRB's Dart `List<int>` only deserializes into an owned
    // `Vec<u8>`; `&[u8]` is unsupported by codegen 2.13.0. The owned bytes are
    // moved all the way into `mint_device_binding`, so nothing needs an allow.
    crate::mobile_node::accept_device_binding(peer_id, device_pubkey)
}

/// Send a signed friend request to a peer (public-DHT discovery, phase 3).
///
/// # Errors
/// Returns an error if the invite cannot be signed or queued.
pub fn send_friend_request(peer_id: String) -> Result<(), String> {
    crate::mobile_node::send_friend_request(peer_id)
}

/// Accept or decline a signed incoming friend request.
///
/// # Errors
/// Returns an error if the request is unknown or the decision cannot be queued.
pub fn respond_friend_request(
    request_id: String,
    responder: String,
    accepted: bool,
) -> Result<(), String> {
    crate::mobile_node::respond_friend_request(request_id, responder, accepted)
}

/// Place an outgoing call: mint a session id, queue its `invite`.
///
/// Returns the fresh `call_id` so the caller can track the session end-to-end
/// (a session ends via [`send_call_signal`] with kind `end`).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
pub fn start_call(peer_id: String) -> Result<String, String> {
    crate::mobile_node::start_call(peer_id)
}

/// Queue a call signal (`accept`/`reject`/`end`) over the calls lane; `call_id`
/// is echoed by every kind and pins the session (mint a fresh one with
/// [`start_call`]).
///
/// # Errors
/// Returns an error if the request is refused by the running node.
pub fn send_call_signal(peer_id: String, call_id: String, kind: String) -> Result<(), String> {
    crate::mobile_node::send_call_signal(peer_id, call_id, kind)
}

/// Open the Rust-owned media session for an accepted call (calls lane, US-044).
/// Inbound voice arrives as a `call_media` event with decoded PCM in `audio`.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn start_call_media(call_id: String, peer_id: String) -> Result<(), String> {
    crate::mobile_node::start_call_media(call_id, peer_id)
}

/// Close the active media session (hang-up, reject, or leaving the call screen).
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn stop_call_media() -> Result<(), String> {
    crate::mobile_node::stop_call_media()
}

/// Encode and send one 16 kHz mono PCM block on the active session.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn send_call_media(call_id: String, pcm: Vec<i16>) -> Result<(), String> {
    crate::mobile_node::send_call_media(call_id, pcm)
}

/// Mute or unmute outgoing audio without tearing the session down.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn set_call_media_mute(muted: bool) -> Result<(), String> {
    crate::mobile_node::set_call_media_mute(muted)
}

/// Send a transient DM typing state (`true` = started, `false` = stopped) on the
/// dedicated typing lane (US-009). Fire-and-forget: no message is persisted or
/// receipt expected by the caller.
///
/// # Errors
/// Returns an error if the request cannot be queued by the running node.
pub fn send_typing(peer_id: String, is_typing: bool) -> Result<(), String> {
    crate::mobile_node::send_typing(peer_id, is_typing)
}

/// Toggle this install's reaction on a message and return the fresh aggregated
/// chips (US-008).
///
/// The change is applied locally first, then synced to the peers holding the
/// message on the dedicated reaction lane.
///
/// # Errors
/// Returns an error if the emoji is invalid or the local change cannot be saved.
pub fn toggle_reaction(
    msg_id: String,
    emoji: String,
) -> Result<Vec<crate::reactions::ReactionSummary>, String> {
    crate::mobile_node::toggle_reaction(msg_id, emoji)
}

/// Load the aggregated reactions for one message (US-008).
#[must_use]
pub fn get_reactions(msg_id: &str) -> Vec<crate::reactions::ReactionSummary> {
    crate::mobile_node::get_reactions(msg_id)
}

/// List the live devices bound to a user, most recent first.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn get_user_devices(user_id: String) -> Result<Vec<MobileDeviceInfo>, String> {
    crate::mobile_api::get_user_devices(user_id)
}

/// Load the canonical Contacts-tab roster in a single round trip.
///
/// # Errors
/// Returns an error if the roster cannot be loaded.
pub fn get_contacts_with_stats() -> Result<Vec<MobileContactRow>, String> {
    crate::mobile_api::get_contacts_with_stats()
}

// --- File shares / folder sync ---

/// One share as both frontends see it. The domain type is deliberately not
/// serializable, so this DTO keeps the FRB and web JSON shapes identical.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileShare {
    /// Stable id shared with peers on the wire.
    pub share_id: String,
    /// Verified id of the owning account.
    pub owner_user_id: String,
    /// Human-readable share name.
    pub name: String,
    /// `private` or `public`.
    pub kind: String,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Real local directory bound to this share, if any.
    pub local_root: Option<String>,
    /// Current manifest revision.
    pub revision: i64,
}

impl From<crate::shares::Share> for MobileShare {
    fn from(share: crate::shares::Share) -> Self {
        Self {
            share_id: share.share_id,
            owner_user_id: share.owner_user_id,
            name: share.name,
            kind: crate::shares::kind_label(share.kind).to_string(),
            public_write: share.public_write,
            local_root: share.local_root,
            revision: i64::try_from(share.revision).unwrap_or(i64::MAX),
        }
    }
}

/// One target user's permission on a share.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileShareGrant {
    /// Verified target user id.
    pub user_id: String,
    /// `readonly` or `readwrite`.
    pub mode: String,
}

impl From<crate::shares::ShareGrant> for MobileShareGrant {
    fn from(grant: crate::shares::ShareGrant) -> Self {
        Self {
            user_id: grant.user_id,
            mode: crate::shares::mode_label(grant.mode).to_string(),
        }
    }
}

fn parse_share_kind(kind: &str) -> Result<crate::shares::ShareKind, String> {
    match kind {
        "private" => Ok(crate::shares::ShareKind::Private),
        "public" => Ok(crate::shares::ShareKind::Public),
        other => Err(format!("invalid share kind: {other}")),
    }
}

fn parse_share_mode(mode: &str) -> Result<crate::shares::ShareMode, String> {
    match mode {
        "readonly" => Ok(crate::shares::ShareMode::ReadOnly),
        "readwrite" => Ok(crate::shares::ShareMode::ReadWrite),
        other => Err(format!("invalid share mode: {other}")),
    }
}

fn local_share_owner() -> Result<String, String> {
    get_my_user_id()?.ok_or_else(|| "local user is not provisioned".to_string())
}

/// Input for [`create_share`]. Grouping the optional native path keeps the FRB
/// signature stable while letting the wrapper consume every owned argument.
#[derive(Debug, Clone)]
pub struct CreateShareParams {
    /// Human-readable share name.
    pub name: String,
    /// `private` or `public`.
    pub kind: String,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Real local directory bound to this share, if any.
    pub local_root: Option<String>,
}

/// Create a share owned by this install's verified user.
///
/// # Errors
/// Returns an error for an invalid name/kind, a missing local user, or a DB failure.
pub fn create_share(params: CreateShareParams) -> Result<MobileShare, String> {
    let CreateShareParams {
        name,
        kind,
        public_write,
        local_root,
    } = params;
    let owner = local_share_owner()?;
    let share = crate::shares::create_share(
        &name,
        &owner,
        parse_share_kind(&kind)?,
        public_write,
        local_root.as_deref(),
    )
    .map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// List every locally known share, owned or accepted from a peer.
///
/// # Errors
/// Returns an error if the share table cannot be read.
pub fn list_shares() -> Result<Vec<MobileShare>, String> {
    let shares = crate::shares::list_shares().map_err(|error| error.to_string())?;
    Ok(shares.into_iter().map(Into::into).collect())
}

/// Load one share by id.
///
/// # Errors
/// Returns an error if the share table cannot be read.
pub fn get_share(share_id: &str) -> Result<Option<MobileShare>, String> {
    let share = crate::shares::get_share(share_id).map_err(|error| error.to_string())?;
    Ok(share.map(Into::into))
}

/// Input for [`bind_share`]. Grouping the optional native path keeps the FRB
/// signature stable while letting the wrapper consume every owned argument.
#[derive(Debug, Clone)]
pub struct BindShareParams {
    /// Share to bind.
    pub share_id: String,
    /// Real local directory, or `None` to clear the binding.
    pub local_root: Option<String>,
}

/// Bind (or clear) the real local folder backing a share.
///
/// # Errors
/// Returns an error for a missing share or a DB failure.
pub fn bind_share(params: BindShareParams) -> Result<(), String> {
    let BindShareParams {
        share_id,
        local_root,
    } = params;
    crate::shares::set_local_root(&share_id, local_root.as_deref())
        .map_err(|error| error.to_string())
}

/// Change a locally owned share's visibility and public-write flag.
///
/// The local user id is resolved here (never accepted from a client), and the
/// canonical store refuses peer-owned shares. `kind` is `private` or `public`.
///
/// # Errors
/// Returns an error for an invalid kind, a missing local user, a peer-owned or
/// unknown share, or a DB failure.
pub fn set_share_visibility(
    share_id: &str,
    kind: &str,
    public_write: bool,
) -> Result<MobileShare, String> {
    let owner = local_share_owner()?;
    let share =
        crate::shares::set_visibility(share_id, &owner, parse_share_kind(kind)?, public_write)
            .map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// Delete a share row. Blobs and the bound folder are left untouched.
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn delete_share(share_id: &str) -> Result<(), String> {
    crate::shares::delete_share(share_id).map_err(|error| error.to_string())
}

/// List the per-user grants on a share.
///
/// # Errors
/// Returns an error if the grant table cannot be read.
pub fn list_share_grants(share_id: &str) -> Result<Vec<MobileShareGrant>, String> {
    let grants = crate::shares::list_grants(share_id).map_err(|error| error.to_string())?;
    Ok(grants.into_iter().map(Into::into).collect())
}

/// Grant (or upgrade) one verified user's access to a private share.
///
/// # Errors
/// Returns an error for an invalid mode or a DB failure.
pub fn set_share_grant(share_id: &str, user_id: &str, mode: &str) -> Result<(), String> {
    crate::shares::set_grant(share_id, user_id, parse_share_mode(mode)?)
        .map_err(|error| error.to_string())
}

/// Revoke one user's grant immediately.
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn remove_share_grant(share_id: &str, user_id: &str) -> Result<(), String> {
    crate::shares::remove_grant(share_id, user_id).map_err(|error| error.to_string())
}

/// Load a share's current versioned manifest.
///
/// # Errors
/// Returns an error if the share has no manifest or the DB read fails.
pub fn load_share_manifest(share_id: &str) -> Result<Option<crate::shares::ShareManifest>, String> {
    match crate::shares::get_share(share_id).map_err(|error| error.to_string())? {
        Some(share) => Ok(share.manifest),
        None => Ok(None),
    }
}

/// Inputs for building a deletion revision of a share manifest.
#[derive(Debug, Clone)]
pub struct ReviseShareManifestForDeletionParams {
    /// Share whose canonical stored manifest is revised.
    pub share_id: String,
    /// Paths to remove; Rust validates them against the stored snapshot.
    pub removed_paths: Vec<String>,
}

/// Build the next revision of a share manifest after deleting selected paths.
///
/// The share id and paths are the only client input; Rust reads the canonical
/// snapshot and preserves its name, id and remaining entries before bumping the
/// revision. The returned manifest still goes through the owner's ACL and base
/// revision check when published.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an empty or unsafe
/// selection, paths absent from the manifest, or a DB failure.
pub fn revise_share_manifest_for_deletion(
    params: ReviseShareManifestForDeletionParams,
) -> Result<crate::shares::ShareManifest, String> {
    let ReviseShareManifestForDeletionParams {
        share_id,
        removed_paths,
    } = params;
    crate::shares::manifest_with_deletions(&share_id, &removed_paths)
        .map_err(|error| error.to_string())
}

/// Inputs for renaming one entry in a share manifest.
#[derive(Debug, Clone)]
pub struct RenameShareManifestEntryParams {
    /// Share whose canonical stored manifest is revised.
    pub share_id: String,
    /// Existing manifest path to rename.
    pub old_path: String,
    /// New manifest path; Rust validates it and rejects collisions.
    pub new_path: String,
}

/// Build the next revision of a share manifest after renaming one entry.
///
/// The share id and the two paths are the only client input; Rust reads the
/// canonical snapshot, validates both paths, rejects a missing source or a
/// colliding target and bumps the revision. The returned manifest still goes
/// through the owner's ACL and base revision check when published.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an invalid or
/// unchanged path, a missing source entry, a target that already exists, or a
/// DB failure.
pub fn revise_share_manifest_for_rename(
    params: RenameShareManifestEntryParams,
) -> Result<crate::shares::ShareManifest, String> {
    let RenameShareManifestEntryParams {
        share_id,
        old_path,
        new_path,
    } = params;
    crate::shares::manifest_with_renamed_entry(&share_id, &old_path, &new_path)
        .map_err(|error| error.to_string())
}

/// Persist a validated manifest and bump the share's revision.
///
/// # Errors
/// Returns an error for an invalid/mismatched manifest or a DB failure.
pub fn save_share_manifest(
    share_id: &str,
    manifest: crate::shares::ShareManifest,
) -> Result<(), String> {
    let manifest = Box::new(manifest);
    crate::shares::save_manifest(share_id, &manifest).map_err(|error| error.to_string())
}

/// Materialise a received offer as a local share row.
///
/// # Errors
/// Returns an error for an invalid offer or a DB failure.
pub fn accept_share_offer(offer: crate::shares::ShareOffer) -> Result<MobileShare, String> {
    let offer = Box::new(offer);
    let share = crate::shares::accept_offer(&offer, None).map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// Snapshot a real local folder into content-addressed blobs and save the
/// resulting manifest. Only native installs can call this with a server path.
///
/// # Errors
/// Returns an error if the folder cannot be read, a blob cannot be stored, or
/// the share is unknown.
pub fn snapshot_share(share_id: &str, root: &str) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::snapshot_share(share_id, std::path::Path::new(root))
        .map_err(|error| error.to_string())
}

/// Add explicit local files to a share manifest.
///
/// Only native installs can call this with server-local paths; the web
/// transport rejects it because browsers cannot name server paths.
/// `allow_symlinks` is an explicit, user-confirmed override for symlinked files
/// or directory components; symlinks are rejected by default.
///
/// # Errors
/// Returns an error if the share is unknown, the manifest is stale/missing,
/// a source path is invalid, or the blob store/DB write fails.
pub fn add_files_to_share(
    share_id: &str,
    paths: &[String],
    allow_symlinks: bool,
) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::add_files_to_share(share_id, paths, allow_symlinks)
        .map_err(|error| error.to_string())
}

/// Add an already-uploaded (content-addressed) file to a share's manifest.
/// Web clients use this after `POST /api/upload` returns a `file_id`.
///
/// # Errors
/// Returns an error if the share or blob is unknown, or persistence fails.
pub fn add_uploaded_file_to_share(
    share_id: &str,
    file_id: &str,
    path: &str,
    mime: Option<String>,
) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::add_uploaded_file_to_share(share_id, file_id, path, mime)
        .map_err(|error| error.to_string())
}

/// Ask a peer for every share we are allowed to read.
///
/// # Errors
/// Returns an error if the node is not running.
pub fn request_peer_shares(peer_id: &str) -> Result<(), String> {
    crate::mobile_node::queue_share_command(crate::SwarmCommand::ListShares {
        peer_id: peer_id.to_string(),
    })
}

/// Ask a share owner for its current manifest.
///
/// # Errors
/// Returns an error if the node is not running.
pub fn request_share_manifest(peer_id: &str, share_id: &str) -> Result<(), String> {
    crate::mobile_node::queue_share_command(crate::SwarmCommand::RequestShareManifest {
        peer_id: peer_id.to_string(),
        share_id: share_id.to_string(),
    })
}

/// Re-advertise one locally known share to a connected peer.
///
/// The offer is rebuilt by [`crate::shares::offer_for_share`], so a local-only
/// unknown-owner marker never becomes an ownership claim on the wire. Callers
/// pass only ids: no frontend can supply a hand-built offer here.
///
/// # Errors
/// Returns an error for an unknown share, a DB failure, or a node that is not
/// running.
pub fn readvertise_share(share_id: &str, peer_id: &str) -> Result<(), String> {
    let offer = crate::shares::offer_for_share(share_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("unknown share: {share_id}"))?;
    crate::mobile_node::queue_share_command(crate::SwarmCommand::SendShareOffer {
        peer_ids: vec![peer_id.to_string()],
        offer: Box::new(offer),
    })
}

/// One discovered share row (a peer's advertisement). Pairs a connection peer
/// with the offer it announced; the same share id from different peers is two
/// rows.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MobileDiscoveredShare {
    pub peer_id: String,
    pub offer: crate::shares::ShareOffer,
}

impl From<MobileDiscoveredShare> for crate::shares::DiscoveredShare {
    fn from(v: MobileDiscoveredShare) -> Self {
        Self {
            peer_id: v.peer_id,
            offer: v.offer,
        }
    }
}

impl From<crate::shares::DiscoveredShare> for MobileDiscoveredShare {
    fn from(v: crate::shares::DiscoveredShare) -> Self {
        Self {
            peer_id: v.peer_id,
            offer: v.offer,
        }
    }
}

/// Merge one discovered share offer into rows using Rust's canonical policy.
///
/// Empty `share_id` offers are ignored. An existing `(peer_id, share_id)` row
/// is replaced by the newer offer.
#[must_use]
pub fn merge_discovered_share_rows(
    rows: Vec<MobileDiscoveredShare>,
    peer_id: String,
    offer: crate::shares::ShareOffer,
) -> Vec<MobileDiscoveredShare> {
    let mut inner: Vec<crate::shares::DiscoveredShare> = rows.into_iter().map(Into::into).collect();
    crate::shares::merge_discovered_share(&mut inner, peer_id, offer);
    inner.into_iter().map(Into::into).collect()
}

/// Submit a new snapshot based on a specific revision. The owner rejects stale
/// writes so the caller must refresh and retry.
///
/// # Errors
/// Returns an error for a negative base revision or a node that is not running.
pub fn publish_share_snapshot(
    peer_id: &str,
    base_revision: i64,
    manifest: crate::shares::ShareManifest,
) -> Result<(), String> {
    let base_revision = u64::try_from(base_revision)
        .map_err(|_| "base revision must be non-negative".to_string())?;
    crate::mobile_node::queue_share_command(crate::SwarmCommand::PublishShareSnapshot {
        peer_id: peer_id.to_string(),
        base_revision,
        manifest: Box::new(manifest),
    })
}

/// Read the persisted database encryption mode (defaults to identity-derived).
///
/// Web-only: the in-process FRB transport has no DB-encryption setting
/// (`FrbNodeApi` reports it unsupported), so codegen must not scan the
/// keychain types behind it.
///
/// # Errors
/// Returns an error if the config cannot be loaded.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_db_encryption_mode() -> Result<String, String> {
    let db_path = crate::db::get_database_url();
    let config = crate::db_encryption::load_config(&db_path);
    Ok(format!("{:?}", config.mode))
}

/// Persist a new database encryption mode. Takes effect on the next restart
/// (the running connection keeps its current key).
///
/// `passphrase` is required for `Passphrase` mode and ignored otherwise.
/// `os_keychain` availability is platform-dependent; falls back to
/// identity-derived when unavailable.
///
/// Web-only, like [`get_db_encryption_mode`]: no FRB binding is generated.
///
/// # Errors
/// Returns an error if the config cannot be saved or the mode is unknown.
#[flutter_rust_bridge::frb(ignore)]
pub fn set_db_encryption_mode(mode: &str, passphrase: Option<&str>) -> Result<(), String> {
    use crate::db_encryption::{DbEncryptionConfig, DbEncryptionMode, new_passphrase_salt};
    let db_path = crate::db::get_database_url();
    let mode = match mode {
        "identityDerived" | "IdentityDerived" => DbEncryptionMode::IdentityDerived,
        "passphrase" | "Passphrase" => DbEncryptionMode::Passphrase,
        "osKeychain" | "OsKeychain" => DbEncryptionMode::OsKeychain,
        "plainText" | "PlainText" => DbEncryptionMode::PlainText,
        other => return Err(format!("unknown encryption mode: {other}")),
    };
    let salt = if mode == DbEncryptionMode::Passphrase {
        match passphrase {
            Some(p) if !p.is_empty() => new_passphrase_salt().to_vec(),
            _ => return Err("passphrase is required for passphrase mode".to_string()),
        }
    } else {
        Vec::new()
    };
    let config = DbEncryptionConfig { mode, salt };
    crate::db_encryption::save_config(&db_path, &config).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "../../tests/unit/unit_api.rs"]
mod tests;
