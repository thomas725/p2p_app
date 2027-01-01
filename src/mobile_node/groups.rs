//! Group chat DTOs and node operations, split out of [`super`].
//!
//! The mobile/web frontends share these DTOs and the queueing/persistence
//! helpers. Group policy (IDs, membership, DB rows) stays in [`crate::groups`];
//! this module only adapts it to the node command bus and JSON/FRB surface.

use super::{
    MobileGroup, MobileGroupMessage, attachment_from_row, blocking_send_cmd,
    hydrate_group_reactions, message_timestamps, sender_nickname_label, store_send_attachment,
};
use crate::{current_timestamp, gen_msg_id};

fn subscribe_group(group_id: &str) -> Result<(), String> {
    if blocking_send_cmd(crate::types::SwarmCommand::SubscribeGroup {
        group_id: group_id.to_owned(),
    }) {
        Ok(())
    } else {
        Err("failed to subscribe group (node not running)".to_string())
    }
}

#[flutter_rust_bridge::frb(ignore)]
pub(super) fn group_to_mobile(
    group: crate::generated::models_queryable::Group,
    member_count: i64,
) -> MobileGroup {
    MobileGroup {
        group_id: group.group_id,
        display_name: group.display_name,
        member_count,
        is_private: group.is_private == 1,
    }
}

#[flutter_rust_bridge::frb(ignore)]
pub(super) fn group_message_to_mobile(
    msg: crate::generated::models_queryable::GroupMessage,
) -> MobileGroupMessage {
    let sender_nickname = sender_nickname_label(msg.sender_nickname.clone(), msg.peer_id.clone());
    let (sent_at, created_at) = message_timestamps(msg.sent_at, &msg.created_at);
    MobileGroupMessage {
        id: msg.id,
        content: msg.content,
        peer_id: msg.peer_id,
        sent: msg.sent == 1,
        confirmed: false,
        edited: msg.edited_at.is_some(),
        msg_id: msg.msg_id,
        reply_to: msg.reply_to_json.as_deref().and_then(crate::reply::decode),
        sent_at,
        created_at,
        sender_nickname,
        attachment: attachment_from_row(msg.attachment_json.as_deref()),
        reactions: Vec::new(),
    }
}

/// Accept a pending group invite: once the local peer records itself as a group
/// member (idempotent — safe to re-accept), the Block-D inbound classifier flips
/// this peer from `GroupInvite`-routing to real `GroupMessage`-routing for that
/// group, and the returned `MobileGroup` hugs the exact same `group_to_mobile`
/// tail a fresh `create_group` returns (List parity in Flutter Groups tab).
///
/// An invite only carries the `group_id` (the stable hash of the group's
/// canonical name — the name itself is unknown here), so when no local `groups`
/// row exists yet one is materialized with the id as fallback display name.
///
/// # Errors
/// Returns an error if the group row cannot be materialized/loaded, membership
/// cannot be recorded, or the group cannot be subscribed.
#[flutter_rust_bridge::frb(ignore)]
pub fn accept_group_invite(group_id: String) -> Result<MobileGroup, String> {
    let group = crate::groups::ensure_group_for_invite(&group_id).map_err(|e| e.to_string())?;
    let local_peer_id = crate::get_local_peer_id()
        .map_err(|e| e.to_string())?
        .to_string();
    crate::groups::record_group_member(&group_id, &local_peer_id).map_err(|e| e.to_string())?;
    // The swarm only receives traffic for subscribed topics, so (like
    // `create_group`) re-subscribe now or the accepted group stays silent
    // until the next restart re-joins saved groups.
    subscribe_group(&group_id)?;
    let member_count = crate::groups::get_group_member_count(&group_id)
        .unwrap_or_default()
        .max(0);
    Ok(group_to_mobile(group, member_count))
}

/// Create a group using the standard `create_public_group` seam, then route
/// the group's local genesis `SubscribeGroup` and return the group's
/// `MobileGroup` shape with its current member count.
///
/// # Errors
///
/// Returns an error if the group name has no non-whitespace content (the
/// canonical `create_public_group` rule), the group cannot be inserted, or the
/// group cannot be subscribed.
#[flutter_rust_bridge::frb(ignore)]
pub fn create_group(name: &str) -> Result<MobileGroup, String> {
    let group = crate::groups::create_public_group(name).map_err(|e| e.to_string())?;
    subscribe_group(&group.group_id)?;
    let member_count = crate::groups::get_group_member_count(&group.group_id)
        .unwrap_or_default()
        .max(0);
    Ok(group_to_mobile(group, member_count))
}

/// Leave a group: drop the local row (messages, membership, the group itself)
/// and unsubscribe from its gossipsub topic so the swarm stops delivering it.
///
/// Local-only by design — public groups have no server-side membership to
/// notify; other members keep their copy of the history.
///
/// # Errors
/// Returns an error if the group rows cannot be deleted.
#[flutter_rust_bridge::frb(ignore)]
pub fn delete_group(group_id: String) -> Result<(), String> {
    crate::groups::delete_group(&group_id).map_err(|e| e.to_string())?;
    let _ = blocking_send_cmd(crate::types::SwarmCommand::UnsubscribeGroup { group_id });
    Ok(())
}

/// List all known groups with their member counts.
#[flutter_rust_bridge::frb(ignore)]
pub fn list_groups() -> Result<Vec<MobileGroup>, String> {
    let summaries = crate::groups::list_groups_with_member_counts().map_err(|e| e.to_string())?;
    Ok(summaries
        .into_iter()
        .map(|s| group_to_mobile(s.group, s.member_count.max(0)))
        .collect())
}

/// Load a group's message history (newest-first from DB, reversed to chronological).
#[flutter_rust_bridge::frb(ignore)]
pub fn load_group_messages(
    group_id: String,
    limit: i64,
) -> Result<Vec<MobileGroupMessage>, String> {
    // `limit` is a message count; clamp a negative/wrapping value to the
    // maximum so the loader simply returns every available row.
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    let msgs =
        crate::groups::load_group_messages(&group_id, limit_usize).map_err(|e| e.to_string())?;
    let mut out: Vec<MobileGroupMessage> = msgs
        .into_iter()
        .rev()
        .map(group_message_to_mobile)
        .collect();
    hydrate_group_reactions(&mut out);
    // Delivery/read receipts (kinds 3/4 share the receipts table): one
    // batched query decorates our rows with the confirmed tick.
    let acked_ids: Vec<String> = out
        .iter()
        .filter(|m| m.sent)
        .filter_map(|m| m.msg_id.clone())
        .collect();
    if let Ok(acked) = crate::messages::confirmed_message_ids(&acked_ids) {
        for m in &mut out {
            m.confirmed = m.sent && m.msg_id.as_ref().is_some_and(|id| acked.contains(id));
        }
    }
    Ok(out)
}

/// Save an outgoing group message, persist to DB, and publish via the swarm.
#[flutter_rust_bridge::frb(ignore)]
pub fn save_outgoing_group(
    group_id: String,
    content: String,
    attachment_path: Option<String>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<MobileGroupMessage, String> {
    let attachment = store_send_attachment(attachment_path)?;
    save_outgoing_group_attached(group_id, content, attachment, reply_to)
}

/// [`save_outgoing_group`] with a pre-stored attachment (files lane §12); see
/// [`super::save_outgoing_broadcast_attached`].
///
/// # Errors
/// Returns an error if the attachment is missing/invalid, the DB write fails,
/// or the message cannot be queued to the swarm.
pub fn save_outgoing_group_attached(
    group_id: String,
    content: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> Result<MobileGroupMessage, String> {
    let msg_id = gen_msg_id();
    let sent_at = current_timestamp();
    let nickname = crate::get_self_nickname().ok().flatten();
    let meta = crate::groups::GroupMessageMeta {
        sender_nickname: nickname.clone(),
        msg_id: Some(msg_id.clone()),
        sent_at: Some(sent_at),
        attachment: attachment.clone(),
        reply_to: reply_to.clone(),
    };
    let msg = crate::groups::save_outgoing_group_message(&group_id, &content, meta)
        .map_err(|e| e.to_string())?;
    let queued = blocking_send_cmd(crate::types::SwarmCommand::PublishGroup {
        group_id,
        content,
        nickname,
        msg_id: Some(msg_id),
        attachment,
        reply_to,
    });
    if !queued {
        return Err(
            "Failed to queue group message (node not running); message was saved locally but not sent"
                .to_string(),
        );
    }
    Ok(group_message_to_mobile(msg))
}
