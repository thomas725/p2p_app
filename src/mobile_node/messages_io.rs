//! Broadcast/DM load and outgoing-save helpers.

use super::ChatMessage;
use super::chat::{hydrate_reactions, mark_confirmed, message_to_chat, store_send_attachment};
use super::{CONNECTED_PEERS, blocking_send_cmd};
use crate::messages::MessageMeta;
use crate::types::SwarmCommand;
use crate::{
    CHAT_TOPIC, current_timestamp, gen_msg_id, load_direct_messages, load_messages,
    mark_message_sent, save_message_with_meta,
};

/// Load broadcast messages (newest-first from DB, reversed to chronological).
#[flutter_rust_bridge::frb(ignore)]
pub fn load_broadcast_messages(limit: i64) -> Result<Vec<ChatMessage>, String> {
    // `limit` is a message count; clamp a negative/wrapping value to the
    // maximum so the loader simply returns every available row.
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    let msgs = load_messages(CHAT_TOPIC, limit_usize).map_err(|e| e.to_string())?;
    let mut out: Vec<ChatMessage> = msgs.into_iter().rev().map(message_to_chat).collect();
    mark_confirmed(&mut out);
    hydrate_reactions(&mut out);
    Ok(out)
}

/// Load DM history with a specific peer (already oldest-first in DB).
#[flutter_rust_bridge::frb(ignore)]
pub fn load_dm_messages(peer_id: String, limit: i64) -> Result<Vec<ChatMessage>, String> {
    // `limit` is a message count; clamp a negative/wrapping value to the
    // maximum so the loader simply returns every available row.
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    let msgs = load_direct_messages(&peer_id, limit_usize).map_err(|e| e.to_string())?;
    let mut out: Vec<ChatMessage> = msgs.into_iter().map(message_to_chat).collect();
    mark_confirmed(&mut out);
    hydrate_reactions(&mut out);
    Ok(out)
}

/// Save an outgoing broadcast message, persist to DB, and send via swarm.
/// Returns the saved `ChatMessage`.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_outgoing_broadcast(
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    let attachment = store_send_attachment(attachment_path)?;
    save_outgoing_broadcast_attached(content, attachment, reply_to)
}

/// [`save_outgoing_broadcast`] with a pre-stored attachment (files lane §12).
///
/// The web upload route (`docs/web_frontend.md`) stores the blob from
/// raw bytes server-side and passes the descriptor straight through, so the
/// path-based step never happens on that flow.
pub fn save_outgoing_broadcast_attached(
    content: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    let msg_id = gen_msg_id();
    let sent_at = current_timestamp();
    let nickname = crate::get_self_nickname().ok().flatten();

    let meta = MessageMeta {
        sender_nickname: nickname.clone(),
        msg_id: Some(msg_id.clone()),
        sent_at: Some(sent_at),
        attachment: attachment.clone(),
        reply_to: reply_to.clone(),
        encrypted: false,
    };
    let msg = save_message_with_meta(&content, None, CHAT_TOPIC, false, None, meta)
        .map_err(|e| e.to_string())?;

    // Send via swarm
    let queued = blocking_send_cmd(SwarmCommand::Publish {
        content,
        nickname,
        msg_id: Some(msg_id.clone()),
        attachment,
        reply_to,
    });

    let chat = message_to_chat(msg);
    // Only claim transmission if the swarm actually accepted the command; a
    // stopped node (closed channel) leaves the message unsent instead of
    // showing a false "sent" checkmark.
    if queued {
        let _ = mark_message_sent(chat.id);
    } else {
        return Err(
            "Failed to queue broadcast (node not running); message was saved locally but not sent"
                .to_string(),
        );
    }

    // Attribute this broadcast to every peer that was online to receive it.
    let connected: Vec<String> = CONNECTED_PEERS
        .lock()
        .map_or_default(|t| t.connected_peer_ids().map(str::to_owned).collect());
    if !connected.is_empty() {
        let _ = crate::peers::record_broadcast_recipients(&msg_id, &connected);
    }

    Ok(chat)
}

/// Save an outgoing DM, persist to DB, and send via swarm.
/// Returns the saved `ChatMessage`.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_outgoing_dm(
    peer_id: String,
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    let attachment = store_send_attachment(attachment_path)?;
    save_outgoing_dm_attached(peer_id, content, attachment, reply_to)
}

/// [`save_outgoing_dm`] with a pre-stored attachment (files lane §12); see
/// [`save_outgoing_broadcast_attached`].
pub fn save_outgoing_dm_attached(
    peer_id: String,
    content: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<ChatMessage, String> {
    let msg_id = gen_msg_id();
    let sent_at = current_timestamp();
    let nickname = crate::get_self_nickname().ok().flatten();

    let meta = MessageMeta {
        sender_nickname: nickname.clone(),
        msg_id: Some(msg_id.clone()),
        sent_at: Some(sent_at),
        attachment: attachment.clone(),
        reply_to: reply_to.clone(),
        encrypted: false,
    };
    let msg = save_message_with_meta(&content, None, CHAT_TOPIC, true, Some(&peer_id), meta)
        .map_err(|e| e.to_string())?;

    // Send via swarm
    let queued = blocking_send_cmd(SwarmCommand::SendDm {
        peer_id,
        content,
        nickname,
        msg_id: Some(msg_id),
        ack_for: None,
        attachment,
        reply_to,
    });

    let chat = message_to_chat(msg);
    if queued {
        let _ = mark_message_sent(chat.id);
    } else {
        return Err(
            "Failed to queue DM (node not running); message was saved locally but not sent"
                .to_string(),
        );
    }
    Ok(chat)
}
