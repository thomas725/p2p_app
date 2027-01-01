//! Message/group history and peer-action facade, split out of [`super`].
//!
//! Broadcast/DM/group load/save/edit/delete, manual dial/lookup and direct
//! invites, the peer blocklist, and group actions. Re-exported through
//! `crate::api` so FRB/web paths and generated glue are unchanged.

use crate::mobile_node::{ChatMessage, MobileGroup, MobileGroupMessage};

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

/// Search one conversation's stored history (broadcast, DM or group).
///
/// Scope selection: `group_id` wins, then `peer_id`, both `None` means the
/// broadcast chat. Results are oldest-first display rows produced entirely by
/// Rust (sender label, snippet, timestamp); a blank query returns no rows.
/// `limit` clamps like the history loaders (a negative value means "every
/// match").
///
/// # Errors
/// Returns an error if the underlying query fails.
pub fn search_chat_messages(
    peer_id: Option<String>,
    group_id: Option<String>,
    query: String,
    limit: i64,
) -> Result<Vec<crate::mobile_node::ChatSearchResult>, String> {
    crate::mobile_node::search_chat_messages(peer_id, group_id, query, limit)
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

/// Send an opt-in read receipt ("seen") for one DM we received.
///
/// Rust owns the policy: nothing is sent when read receipts are disabled in
/// Settings (the call then returns `false`). The receipt travels on the DM
/// lane fire-and-forget, so an offline sender simply never learns.
///
/// # Errors
/// Returns an error if the node is not running and the receipt could not be
/// queued.
pub fn mark_dm_seen(peer_id: String, msg_id: String) -> Result<bool, String> {
    crate::mobile_node::send_seen_receipt(peer_id, msg_id)
}

/// Publish an opt-in read receipt ("seen") for one group message we received.
///
/// Rust owns the policy: nothing is sent when read receipts are disabled.
///
/// # Errors
/// Returns an error if the node is not running and the receipt could not be
/// queued.
pub fn mark_group_seen(group_id: String, msg_id: String) -> Result<bool, String> {
    crate::mobile_node::send_group_seen_receipt(group_id, msg_id)
}

/// Which of the given message ids a recipient marked as read (seen kinds 2/4).
/// The batched counterpart of the delivery tick: chat screens decorate loaded
/// rows in one round trip instead of a query per row.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn dm_seen_message_ids(msg_ids: Vec<String>) -> Vec<String> {
    crate::messages::seen_message_ids(&msg_ids)
        .unwrap_or_default()
        .into_iter()
        .collect()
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
/// Render one conversation's stored history as export text.
///
/// Scope picked from the flat arguments exactly like the search facade:
/// `group_id` wins, then `peer_id` (DM), both `None` = broadcast chat.
/// Every display string (sender label, body, timestamp) is produced by the
/// canonical Rust formatter, so frontends only save the returned text.
///
/// # Errors
/// Returns an error if the history query fails.
#[flutter_rust_bridge::frb(sync)]
pub fn export_chat_transcript(
    peer_id: Option<String>,
    group_id: Option<String>,
    limit: i64,
) -> Result<String, String> {
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    crate::export::chat_transcript_text(peer_id.as_deref(), group_id.as_deref(), limit_usize)
        .map_err(|e| e.to_string())
}

/// Whether an attachment should render as an image thumbnail (Raster formats
/// only; SVG never renders inline). Rust owns the decision; the frontend
/// only decodes the blob it is handed when this returns `true`.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn attachment_is_image(mime: Option<String>, name: String) -> bool {
    crate::files::is_image_attachment(mime.as_deref(), &name)
}
