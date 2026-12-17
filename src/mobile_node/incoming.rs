//! Incoming message persistence.

use super::ChatMessage;
use super::chat::message_to_chat;
use crate::messages::MessageMeta;
use crate::{CHAT_TOPIC, p2plog_debug, save_message_with_meta};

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

/// Save an incoming message (broadcast or DM) to the database.
///
/// `latency` is the measured round-trip time of the live event; it decorates
/// the returned [`ChatMessage`] only (never written to the database), matching
/// the TUI's in-memory rendering. `encrypted` is the live US-042 flag and *is*
/// persisted, so a reloaded DM still shows the lock marker.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_incoming_message(data: IncomingMessageData) -> Result<ChatMessage, String> {
    let IncomingMessageData {
        content,
        peer_id,
        is_direct,
        nickname,
        latency,
        msg_id,
        reply_to,
        attachment,
        encrypted,
    } = data;
    // Nickname-only payloads are the connect-time name-exchange side channel
    // (`types::is_nickname_only`), not chat. `next_event` already drops them
    // before any frontend sees them; refusing here keeps a caller that bypasses
    // that filter from ever writing an empty chat row.
    if crate::types::is_nickname_only(
        &content,
        nickname.as_deref(),
        attachment.is_some(),
        reply_to.is_some(),
    ) {
        return Err("nickname-only messages are name updates, not chat rows".to_string());
    }
    let target = is_direct.then_some(peer_id.as_str());
    // Ensure the peer row exists (and gets a generated petname if it's a
    // silent peer seen for the first time / before this feature) so the
    // message's sender label can resolve to a name instead of a raw ID.
    if let Err(e) = crate::save_peer(&peer_id, &[]) {
        p2plog_debug(format!("Failed to ensure peer on incoming message: {e}"));
    }
    let meta = MessageMeta {
        sender_nickname: nickname,
        msg_id,
        sent_at: None,
        attachment,
        reply_to,
        encrypted,
    };
    let msg = save_message_with_meta(
        &content,
        Some(&peer_id),
        CHAT_TOPIC,
        is_direct,
        target,
        meta,
    )
    .map_err(|e| e.to_string())?;
    let mut chat = message_to_chat(msg);
    chat.latency = latency;
    Ok(chat)
}
