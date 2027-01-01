//! Group-message handling, split out of [`super`].
//!
//! Group traffic is gossipsub: inbound messages are persisted centrally
//! (the DB is the single source of truth), backfill requests are answered
//! from stored history, and `PublishGroup`/`SubscribeGroup`/`UnsubscribeGroup`
//! are dispatched from the command handler. Policy stays in `crate::groups`;
//! this file is the wire glue and keeps the long handlers out of the swarm
//! event loop.

use super::{AppBehaviour, current_timestamp};
use crate::file_transfer::maybe_start_fetch;
use crate::types::SwarmEvent;
use crate::{p2plog_debug, p2plog_error};
use libp2p::gossipsub;
use libp2p::swarm::Swarm;
use tokio::sync::mpsc;

/// Whether an incoming-message save actually inserted a new row.
///
/// `Ok(None)` is a mesh retransmit already persisted on an earlier delivery;
/// `Err` is a failed write. Neither may be forwarded to a frontend: the TUI
/// appends live events to its in-memory history without its own dedup, and a
/// row that never persisted would vanish on the next reload. Mirrors the DM
/// replay guard (`messages::incoming_dm_exists`).
pub(super) const fn newly_persisted<T, E>(saved: &Result<Option<T>, E>) -> bool {
    matches!(saved, Ok(Some(_)))
}

/// Run a fallible operation up to `attempts` times, returning the first success.
///
/// Gossipsub dedups by message id, so it never redelivers a message we already
/// saw — a single transient failure saving an incoming message (brief lock
/// contention, a connection/migration hiccup) would lose that message forever.
/// The save is `ON CONFLICT DO NOTHING`, so a retry is safe: if the first attempt
/// did commit before reporting an error, the retry returns `Ok(None)` and the
/// normal duplicate path absorbs it. No sleep between attempts — SQLite's own
/// `busy_timeout` already covers contention, so an immediate retry suffices.
pub(super) fn retry_transient<T, E>(
    mut attempts: usize,
    mut f: impl FnMut() -> Result<T, E>,
) -> Result<T, E> {
    loop {
        match f() {
            Ok(value) => return Ok(value),
            Err(_) if attempts > 1 => {
                attempts = attempts.saturating_sub(1);
            }
            Err(err) => return Err(err),
        }
    }
}

/// Number of attempts for a transient receive-path DB write.
pub(super) const INCOMING_SAVE_ATTEMPTS: usize = 3;

pub(super) fn is_nickname_only_group_msg(group_msg: &crate::GroupMessage) -> bool {
    crate::types::is_nickname_only(
        &group_msg.content,
        group_msg.nickname.as_deref(),
        group_msg.attachment.is_some(),
        group_msg.reply_to.is_some(),
    )
}

/// Record and surface one group delivery/read receipt control message.
/// Returns `true` when the inbound message was a receipt (the caller stops).
async fn handle_group_receipt(
    group_msg: &crate::GroupMessage,
    peer_id_str: &str,
    event_tx: &mpsc::Sender<SwarmEvent>,
) -> bool {
    let (target, kind) = if let Some(target) = &group_msg.ack_for {
        (target, crate::messages::RECEIPT_KIND_DELIVERY_GROUP)
    } else if let Some(target) = &group_msg.seen_for {
        (target, crate::messages::RECEIPT_KIND_SEEN_GROUP)
    } else {
        return false;
    };
    if let Err(e) =
        crate::messages::save_receipt(target, peer_id_str, kind, crate::current_timestamp())
    {
        p2plog_debug(format!("Failed to save group receipt: {e}"));
    }
    let _ = event_tx
        .send(SwarmEvent::Receipt {
            peer_id: peer_id_str.to_string(),
            ack_for: target.clone(),
            kind,
            received_at: group_msg.sent_at,
        })
        .await;
    true
}

pub(super) async fn handle_group_message(
    message: gossipsub::Message,
    author: libp2p::PeerId,
    relay: libp2p::PeerId,
    event_tx: &mpsc::Sender<SwarmEvent>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    // `author` is the signed publisher; `relay` is only the last hop that
    // forwarded this message to us. Attribution, membership and the synthetic
    // id must use the author so the same message gets the same id on every
    // path (and dedup holds); only the attachment fetch uses the relay.
    let peer_id_str = author.to_string();
    let topic = message.topic.to_string();
    let Some(group_id) = crate::groups::group_id_from_topic(&topic) else {
        p2plog_debug(format!("Ignoring malformed group topic: {topic:?}"));
        return;
    };

    match serde_json::from_slice::<crate::GroupMessage>(&message.data) {
        Ok(group_msg) => {
            // Public groups discover membership from traffic; recording is
            // idempotent per (group_id, peer_id).
            if let Err(e) = crate::groups::record_group_member(group_id, &peer_id_str) {
                p2plog_debug(format!("Failed to record group member: {e:?}"));
            }
            // Group delivery/read receipts are control traffic on the same
            // topic: record them, notify, and stop — never persisted as chat
            // rows, never acked again (that would ping-pong forever).
            if handle_group_receipt(&group_msg, &peer_id_str, event_tx).await {
                return;
            }
            // A nickname-only group message is a name update, not chat content.
            // Record it and notify frontends, but never persist an empty chat row.
            if is_nickname_only_group_msg(&group_msg) {
                if let Some(nick) = group_msg.nickname.as_deref() {
                    let _ = crate::nickname::record_peer_received_name_change(&peer_id_str, nick);
                }
                let _ = event_tx
                    .send(SwarmEvent::GroupMessage(crate::GroupMessageEvent {
                        group_id: group_id.to_string(),
                        content: String::new(),
                        peer_id: peer_id_str,
                        nickname: group_msg.nickname,
                        msg_id: None,
                        attachment: None,
                        reply_to: None,
                    }))
                    .await;
                return;
            }
            // The persisted row and the live event must expose the same id, so a
            // reply captured from a transient event stays replyable after a
            // reload (including the synthetic id for wire-less messages).
            let event_msg_id = crate::groups::incoming_group_msg_id(
                group_id,
                &peer_id_str,
                &group_msg.content,
                group_msg.sent_at,
                group_msg.msg_id.clone(),
            );
            let saved = retry_transient(INCOMING_SAVE_ATTEMPTS, || {
                crate::groups::save_incoming_group_message(
                    group_id,
                    &peer_id_str,
                    &group_msg.content,
                    crate::groups::GroupMessageMeta {
                        sender_nickname: group_msg.nickname.clone(),
                        msg_id: group_msg.msg_id.clone(),
                        sent_at: group_msg.sent_at,
                        attachment: group_msg.attachment.clone(),
                        reply_to: group_msg.reply_to.clone(),
                    },
                )
            });
            // Only a freshly persisted row reaches a frontend. The DB is the
            // single source of truth for group history, and the TUI appends
            // live events to its in-memory history without its own dedup — so
            // a mesh retransmit (Ok(None)) would render twice. This mirrors the
            // DM replay guard (`incoming_dm_exists`). A failed save must not
            // surface a row that is absent on the next reload either.
            match &saved {
                Ok(Some(_)) => {}
                Ok(None) => p2plog_debug(format!(
                    "Dropped duplicate group message {} in {group_id}",
                    group_msg.msg_id.clone().unwrap_or_default()
                )),
                Err(e) => p2plog_debug(format!("Failed to save group message: {e:?}")),
            }
            if !newly_persisted(&saved) {
                return;
            }

            // Attachments (files lane §12) are pulled from the last hop that
            // can serve the blob, not from the signed publisher (which may be
            // several relays away).
            if let Some(attachment) = group_msg.attachment.as_ref() {
                maybe_start_fetch(&relay, attachment, swarm);
            }

            let _ = event_tx
                .send(SwarmEvent::GroupMessage(crate::GroupMessageEvent {
                    group_id: group_id.to_string(),
                    content: group_msg.content,
                    peer_id: peer_id_str,
                    nickname: group_msg.nickname,
                    msg_id: Some(event_msg_id.clone()),
                    attachment: group_msg.attachment,
                    reply_to: group_msg.reply_to,
                }))
                .await;

            // Delivery receipt (opt-in per-member): tell the group we
            // persisted this row, on the same topic. Control traffic is
            // never itself acked (see the inbound branch above).
            publish_group_receipt(group_id, Some(&event_msg_id), None, swarm);
        }
        Err(e) => {
            p2plog_debug(format!(
                "Failed to parse group message from peer {peer_id_str} on {topic:?}: {e}"
            ));
        }
    }
}

/// Answer a group backfill request (backlog §11.5) by re-publishing our stored
/// messages newer than the requester's watermark on the main group topic.
///
/// Only members that know the group *and* hold history newer than the
/// requester's `after` respond — they are the ones that were online across
/// part of the gap. Answers flow through the normal group-message path, so the
/// requester's `(group_id, msg_id)` unique index (plus the `nil:` synthetic
/// key for id-less messages) absorbs every overlap and the user sees the gap
/// fill exactly once. Bounded to [`crate::types::MAX_MESSAGE_HISTORY`].
pub(super) fn handle_backfill_request(
    message: &gossipsub::Message,
    peer_id: libp2p::PeerId,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let topic = message.topic.to_string();
    let Some(group_id) = crate::groups::group_id_from_backfill_topic(&topic) else {
        p2plog_debug(format!("Ignoring malformed backfill topic: {topic:?}"));
        return;
    };
    let Ok(request) = serde_json::from_slice::<crate::GroupBackfillRequest>(&message.data) else {
        p2plog_debug(format!("Ignoring malformed backfill request on {topic:?}"));
        return;
    };
    if request.group_id != group_id {
        p2plog_debug(format!(
            "Ignoring backfill request for {} on {topic:?}",
            request.group_id
        ));
        return;
    }
    // Never revive a deleted/unknown group, and never answer when our history
    // is no newer than the requester's watermark (nothing to contribute).
    if crate::groups::find_group(group_id).ok().flatten().is_none() {
        return;
    }
    let Ok(Some(latest)) = crate::groups::latest_group_sent_at(group_id) else {
        return;
    };
    if latest <= request.after {
        return;
    }

    // Public groups discover membership from traffic; recording is idempotent.
    if let Err(e) = crate::groups::record_group_member(group_id, &peer_id.to_string()) {
        p2plog_debug(format!("Failed to record group member: {e:?}"));
    }

    let Ok(history) = crate::groups::load_group_messages_after(
        group_id,
        request.after,
        crate::types::MAX_MESSAGE_HISTORY,
    ) else {
        return;
    };
    let topic = gossipsub::IdentTopic::new(crate::groups::group_topic(group_id));
    for row in history {
        let msg = crate::GroupMessage {
            group_id: row.group_id,
            content: row.content,
            sent_at: row.sent_at,
            nickname: row.sender_nickname,
            msg_id: row.msg_id,
            attachment: row
                .attachment_json
                .as_deref()
                .and_then(crate::files::attachment_from_json),
            reply_to: row.reply_to_json.as_deref().and_then(crate::reply::decode),
            ack_for: None,
            seen_for: None,
        };
        let Ok(json) = serde_json::to_string(&msg) else {
            continue;
        };
        if let Err(e) = swarm
            .behaviour_mut()
            .gossipsub
            .publish(topic.clone(), json.as_bytes())
        {
            p2plog_debug(format!("Failed to publish backfill answer: {e:?}"));
            break;
        }
    }
}
/// Build a `GroupMessage` carrying an immutable reply snapshot (US-006).
#[must_use]
pub fn build_group_message_with_reply(
    group_id: String,
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
) -> crate::GroupMessage {
    crate::GroupMessage {
        group_id,
        content,
        sent_at: Some(current_timestamp()),
        nickname,
        msg_id,
        attachment,
        reply_to: crate::reply::canonicalized_option(reply_to),
        ack_for: None,
        seen_for: None,
    }
}
pub(super) fn publish_group(
    content: String,
    nickname: Option<String>,
    msg_id: Option<String>,
    group_id: String,
    attachment: Option<crate::files::MessageAttachment>,
    reply_to: Option<crate::ReplyRef>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let topic = gossipsub::IdentTopic::new(crate::groups::group_topic(&group_id));
    let msg =
        build_group_message_with_reply(group_id, content, nickname, msg_id, attachment, reply_to);
    if let Ok(json) = serde_json::to_string(&msg) {
        match swarm
            .behaviour_mut()
            .gossipsub
            .publish(topic, json.as_bytes())
        {
            Ok(gossipsub::MessageId(id)) => {
                p2plog_debug(format!(
                    "Published group message: {}",
                    String::from_utf8_lossy(&id)
                ));
            }
            Err(e) => {
                p2plog_error(format!("Failed to publish group message: {e:?}"));
            }
        }
    }
}

/// Publish a group delivery (`ack_for`) or read (`seen_for`) receipt control
/// message on the group topic. Exactly one target is set. Receipts are
/// best-effort gossip: a publish failure never blocks the chat path.
pub(super) fn publish_group_receipt(
    group_id: &str,
    ack_for: Option<&str>,
    seen_for: Option<&str>,
    swarm: &mut Swarm<AppBehaviour>,
) {
    let msg = crate::GroupMessage {
        group_id: group_id.to_string(),
        content: String::new(),
        sent_at: Some(current_timestamp()),
        nickname: None,
        msg_id: None,
        attachment: None,
        reply_to: None,
        ack_for: ack_for.map(str::to_string),
        seen_for: seen_for.map(str::to_string),
    };
    let topic = gossipsub::IdentTopic::new(crate::groups::group_topic(group_id));
    if let Ok(json) = serde_json::to_string(&msg)
        && let Err(e) = swarm
            .behaviour_mut()
            .gossipsub
            .publish(topic, json.as_bytes())
    {
        p2plog_error(format!("Failed to publish group receipt: {e:?}"));
    }
}

/// The gossipsub topics a group membership spans: the main chat topic and the
/// store-and-forward backfill topic (§11.5). Both [`subscribe_to_group`] and
/// [`unsubscribe_from_group`] derive their topics from this one list, so
/// leaving a group can never forget a topic that joining it subscribed to.
pub(super) fn group_topics(group_id: &str) -> [gossipsub::IdentTopic; 2] {
    [
        gossipsub::IdentTopic::new(crate::groups::group_topic(group_id)),
        gossipsub::IdentTopic::new(crate::groups::group_backfill_topic(group_id)),
    ]
}

pub(super) fn subscribe_to_group(group_id: &str, swarm: &mut Swarm<AppBehaviour>) {
    let [topic, backfill_topic] = group_topics(group_id);
    match swarm.behaviour_mut().gossipsub.subscribe(&topic) {
        Ok(true) => p2plog_debug(format!("Subscribed to group {group_id}")),
        Ok(false) => p2plog_debug(format!("Already subscribed to group {group_id}")),
        Err(e) => p2plog_error(format!("Failed to subscribe to group {group_id}: {e:?}")),
    }
    // Backfill (backlog §11.5): join the group's backfill topic and request
    // everything newer than our newest stored message. Members online across
    // the gap answer by re-publishing that history on the main topic; dedup
    // absorbs overlaps. On (re)subscribe of an already-current group the
    // watermark matches our latest, so nothing is answered.
    let request = crate::GroupBackfillRequest {
        group_id: group_id.to_string(),
        after: crate::groups::latest_group_sent_at(group_id)
            .ok()
            .flatten()
            .unwrap_or(0.0),
    };
    if let Err(e) = swarm.behaviour_mut().gossipsub.subscribe(&backfill_topic) {
        p2plog_error(format!(
            "Failed to subscribe to backfill topic for {group_id}: {e:?}"
        ));
    }
    if let Ok(json) = serde_json::to_string(&request) {
        let _ = swarm
            .behaviour_mut()
            .gossipsub
            .publish(backfill_topic, json.as_bytes());
    }
}
pub(super) fn unsubscribe_from_group(group_id: &str, swarm: &mut Swarm<AppBehaviour>) {
    // `subscribe_to_group` joins both topics (§11.5), so leaving must drop
    // both: leaving only the main topic kept stale mesh membership for a
    // group whose row is already gone.
    let [topic, backfill_topic] = group_topics(group_id);
    if swarm.behaviour_mut().gossipsub.unsubscribe(&topic) {
        p2plog_debug(format!("Unsubscribed from group {group_id}"));
    } else {
        p2plog_debug(format!("Was not subscribed to group {group_id}"));
    }
    if swarm.behaviour_mut().gossipsub.unsubscribe(&backfill_topic) {
        p2plog_debug(format!(
            "Unsubscribed from backfill topic for group {group_id}"
        ));
    }
}
