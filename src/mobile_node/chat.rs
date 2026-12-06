//! Chat message DTOs and mapping helpers, split out of [`super`].
//!
//! Persistence and command queueing stay in the parent module; this file owns
//! the shared DTO shapes and pure row-to-DTO mapping/hydration helpers.

use crate::p2plog_debug;
use chrono::TimeZone;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};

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

fn mobile_attachment(att: crate::files::MessageAttachment) -> MobileAttachment {
    let chip = crate::files::file_chip(&att);
    MobileAttachment {
        file_id: att.file_id,
        name: att.name,
        size: i64::try_from(att.size).unwrap_or(i64::MAX),
        size_label: crate::files::format_file_size(att.size),
        chip,
        mime: att.mime,
    }
}

impl From<MobileAttachment> for crate::files::MessageAttachment {
    fn from(att: MobileAttachment) -> Self {
        Self {
            file_id: att.file_id,
            name: att.name,
            size: u64::try_from(att.size).unwrap_or(u64::MAX),
            mime: att.mime,
        }
    }
}

pub(super) fn attachment_from_row(attachment_json: Option<&str>) -> Option<MobileAttachment> {
    attachment_json
        .and_then(crate::files::attachment_from_json)
        .map(mobile_attachment)
}

/// Resolve a message's sender label, shared by DMs/broadcasts and group chats.
pub(super) fn sender_nickname_label(
    sender_nickname: Option<String>,
    peer_id: Option<String>,
) -> Option<String> {
    match (sender_nickname, peer_id) {
        (Some(nick), Some(pid)) => {
            let suffix = crate::fmt::peer_id_suffix(&pid);
            Some(format!("{nick} ({suffix})"))
        }
        (Some(nick), None) => Some(nick),
        (None, Some(pid)) => crate::get_peer_display_name(&pid).ok(),
        (None, None) => None,
    }
}

/// Display timestamps shared by message-like rows.
pub(super) fn message_timestamps(
    sent_at: Option<f64>,
    created_at: &chrono::NaiveDateTime,
) -> (Option<String>, String) {
    let sent_at = sent_at.map(|t| {
        let secs = t.to_i64().unwrap_or_default();
        chrono::DateTime::from_timestamp(secs, 0)
            .unwrap_or_default()
            .with_timezone(&chrono::Local)
            .format("%H:%M")
            .to_string()
    });
    let created_at = chrono::Utc
        .from_utc_datetime(created_at)
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    (sent_at, created_at)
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
    /// True once a recipient acknowledged this (outgoing) message.
    pub confirmed: bool,
    /// True when the body was edited locally after sending (US-005).
    pub edited: bool,
    /// Round-trip latency of a *live* incoming message.
    pub latency: Option<String>,
    /// Aggregated reactions on this message (US-008).
    pub reactions: Vec<crate::reactions::ReactionSummary>,
}

pub(super) fn message_to_chat(msg: crate::generated::models_queryable::Message) -> ChatMessage {
    let sender_nickname = sender_nickname_label(msg.sender_nickname.clone(), msg.peer_id.clone());
    let (sent_at, created_at) = message_timestamps(msg.sent_at, &msg.created_at);
    ChatMessage {
        id: msg.id,
        content: msg.content,
        peer_id: msg.peer_id,
        origin: ChatMessageOrigin {
            is_broadcast: msg.is_direct == 0,
            sent: msg.sent == 1,
        },
        target_peer: msg.target_peer,
        msg_id: msg.msg_id,
        reply_to: msg.reply_to_json.as_deref().and_then(crate::reply::decode),
        sent_at,
        created_at,
        sender_nickname,
        attachment: attachment_from_row(msg.attachment_json.as_deref()),
        encrypted: msg.encrypted != 0,
        confirmed: false,
        edited: msg.edited_at.is_some(),
        latency: None,
        reactions: Vec::new(),
    }
}

pub(super) fn mark_confirmed(messages: &mut [ChatMessage]) {
    let ids: Vec<String> = messages
        .iter()
        .filter(|m| m.origin.sent)
        .filter_map(|m| m.msg_id.clone())
        .collect();
    if ids.is_empty() {
        return;
    }
    match crate::messages::confirmed_message_ids(&ids) {
        Ok(confirmed) => {
            for m in messages.iter_mut() {
                m.confirmed =
                    m.origin.sent && m.msg_id.as_ref().is_some_and(|id| confirmed.contains(id));
            }
        }
        Err(e) => p2plog_debug(format!("Failed to load message receipts: {e}")),
    }
}

pub(super) fn hydrate_reactions(messages: &mut [ChatMessage]) {
    let ids: Vec<String> = messages.iter().filter_map(|m| m.msg_id.clone()).collect();
    let all = crate::reactions::summaries_for_many(&ids);
    for m in messages.iter_mut() {
        if let Some(id) = &m.msg_id {
            m.reactions = all.get(id).cloned().unwrap_or_default();
        }
    }
}

pub(super) fn hydrate_group_reactions(messages: &mut [super::MobileGroupMessage]) {
    let ids: Vec<String> = messages.iter().filter_map(|m| m.msg_id.clone()).collect();
    let all = crate::reactions::summaries_for_many(&ids);
    for m in messages.iter_mut() {
        if let Some(id) = &m.msg_id {
            m.reactions = all.get(id).cloned().unwrap_or_default();
        }
    }
}

pub(super) fn store_send_attachment(
    attachment_path: Option<String>,
) -> Result<Option<crate::files::MessageAttachment>, String> {
    attachment_path.map_or(Ok(None), |path| {
        crate::files::store_outgoing_file(&path)
            .map(Some)
            .map_err(|e| e.to_string())
    })
}
