//! Chat message DTOs and mapping helpers, split out of [`super`].
//!
//! Persistence and command queueing stay in the parent module; this file owns
//! the shared DTO shapes and pure row-to-DTO mapping/hydration helpers.

use super::{ChatMessage, ChatMessageOrigin, MobileAttachment};
use crate::p2plog_debug;
use chrono::TimeZone;
use num_traits::ToPrimitive;

#[flutter_rust_bridge::frb(ignore)]
pub fn mobile_attachment(att: crate::files::MessageAttachment) -> MobileAttachment {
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

#[flutter_rust_bridge::frb(ignore)]
pub fn attachment_from_row(attachment_json: Option<&str>) -> Option<MobileAttachment> {
    attachment_json
        .and_then(crate::files::attachment_from_json)
        .map(mobile_attachment)
}

/// Resolve a message's sender label, shared by DMs/broadcasts and group chats.
#[flutter_rust_bridge::frb(ignore)]
pub fn sender_nickname_label(
    sender_nickname: Option<String>,
    peer_id: Option<String>,
) -> Option<String> {
    match (sender_nickname, peer_id) {
        (Some(nick), Some(pid)) => {
            let suffix = crate::fmt::peer_id_suffix(&pid);
            Some(format!("{nick} ({suffix})"))
        }
        (Some(nick), None) => Some(nick),
        (None, Some(pid)) => Some(crate::get_peer_display_name_or_short(&pid)),
        (None, None) => None,
    }
}

/// Display timestamps shared by message-like rows.
#[flutter_rust_bridge::frb(ignore)]
pub fn message_timestamps(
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

#[flutter_rust_bridge::frb(ignore)]
pub fn message_to_chat(msg: crate::generated::models_queryable::Message) -> ChatMessage {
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

#[flutter_rust_bridge::frb(ignore)]
pub fn mark_confirmed(messages: &mut [ChatMessage]) {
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

#[flutter_rust_bridge::frb(ignore)]
pub fn hydrate_reactions(messages: &mut [ChatMessage]) {
    let ids: Vec<String> = messages.iter().filter_map(|m| m.msg_id.clone()).collect();
    let all = crate::reactions::summaries_for_many(&ids);
    for m in messages.iter_mut() {
        if let Some(id) = &m.msg_id {
            m.reactions = all.get(id).cloned().unwrap_or_default();
        }
    }
}

#[flutter_rust_bridge::frb(ignore)]
pub fn hydrate_group_reactions(messages: &mut [super::MobileGroupMessage]) {
    let ids: Vec<String> = messages.iter().filter_map(|m| m.msg_id.clone()).collect();
    let all = crate::reactions::summaries_for_many(&ids);
    for m in messages.iter_mut() {
        if let Some(id) = &m.msg_id {
            m.reactions = all.get(id).cloned().unwrap_or_default();
        }
    }
}

#[flutter_rust_bridge::frb(ignore)]
pub fn store_send_attachment(
    attachment_path: Option<String>,
) -> Result<Option<crate::files::MessageAttachment>, String> {
    attachment_path.map_or(Ok(None), |path| {
        crate::files::store_outgoing_file(&path)
            .map(Some)
            .map_err(|e| e.to_string())
    })
}
