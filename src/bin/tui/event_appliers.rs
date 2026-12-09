//! Pure state mutations for inbound swarm events, split out of
//! `command_processor`.
//!
//! Every function here only touches `AppState` (and writes through the
//! canonical `p2p_app` persistence helpers); the async event handlers in
//! [`super::command_events`] own the locking and command sends. Keeping the
//! mutations separate makes them directly testable without a runtime.

use super::state::{AppState, trim_history};
use p2p_app::types::{MAX_DM_HISTORY, MAX_MESSAGE_HISTORY};
use p2p_app::{DisplayMessage, PeerRecord, p2plog_debug};
use std::collections::HashMap;

#[cfg(test)]
pub(super) fn sort_peers_by_last_seen(state: &mut AppState) {
    state.peer_selection =
        p2p_app::tui_helpers::sort_peers_by_last_seen(&mut state.peers, state.peer_selection);
}

pub(super) fn upsert_peer_last_seen(
    state: &mut AppState,
    peer_id: &str,
    seen_at: chrono::NaiveDateTime,
) {
    let seen_str = p2p_app::format_peer_datetime(seen_at);
    state.peer_selection = p2p_app::tui_helpers::upsert_peer_last_seen(
        &mut state.peers,
        state.peer_selection,
        peer_id,
        &seen_str,
    );
}

/// Whether a conversation's pane is scrolled away from the newest message.
///
/// A missing scroll-state entry means the pane was never scrolled, so it is
/// effectively pinned to the bottom and must not accrue unread markers.
fn is_scrolled_up(scroll_state: &HashMap<String, (usize, bool)>, key: &str) -> bool {
    scroll_state
        .get(key)
        .is_some_and(|&(_, auto_scroll)| !auto_scroll)
}

/// Pure state mutation for incoming broadcast messages. Returns the formatted message string.
pub(super) fn apply_broadcast_to_state(
    state: &mut AppState,
    content: &str,
    peer_id: &str,
    latency: Option<&str>,
    msg_id: Option<String>,
    reply_to: Option<&p2p_app::ReplyRef>,
) -> String {
    let ts = p2p_app::format_now();
    let sender = p2p_app::transcript::sender_tag(
        None,
        Some(peer_id),
        &state.local_nicknames,
        &state.received_nicknames,
        &state.own_nickname,
    );
    let msg = p2p_app::transcript::render(&ts, latency, &sender, content, reply_to);
    state.messages.push_back(DisplayMessage {
        text: msg.clone(),
        sender_peer_id: Some(peer_id.to_string()),
    });
    state.message_ids.push_back(msg_id);
    // Live inbound events have no DB id; the DB loader fills it on restart.
    state.message_db_ids.push_back(None);
    trim_history(&mut state.messages, MAX_MESSAGE_HISTORY);
    trim_history(&mut state.message_ids, MAX_MESSAGE_HISTORY);
    trim_history(&mut state.message_db_ids, MAX_MESSAGE_HISTORY);
    state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Chat);
    if !state.auto_scroll.chat {
        state.chat_unread_count = state.chat_unread_count.saturating_add(1);
    }
    msg
}

/// Pure state mutation for incoming direct messages. Returns the formatted message string.
pub(super) fn apply_dm_to_state(
    state: &mut AppState,
    content: &str,
    peer_id: &str,
    latency: Option<&str>,
    msg_id: Option<String>,
    reply_to: Option<&p2p_app::ReplyRef>,
) -> String {
    let ts = p2p_app::format_now();
    let sender = p2p_app::transcript::sender_tag(
        None,
        Some(peer_id),
        &state.local_nicknames,
        &state.received_nicknames,
        &state.own_nickname,
    );
    let msg = p2p_app::transcript::render(&ts, latency, &sender, content, reply_to);
    state
        .dm_message_ids
        .entry(peer_id.to_string())
        .or_default()
        .push_back(msg_id);
    state
        .dm_message_db_ids
        .entry(peer_id.to_string())
        .or_default()
        .push_back(None);
    let dm_msgs = state.dm_messages.entry(peer_id.to_string()).or_default();
    dm_msgs.push_back(msg.clone());
    trim_history(dm_msgs, MAX_DM_HISTORY);
    if let Some(ids) = state.dm_message_ids.get_mut(peer_id) {
        trim_history(ids, MAX_DM_HISTORY);
    }
    if let Some(ids) = state.dm_message_db_ids.get_mut(peer_id) {
        trim_history(ids, MAX_DM_HISTORY);
    }
    state
        .invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()));
    if is_scrolled_up(&state.dm_scroll_state, peer_id) {
        let unread = state
            .dm_unread_count
            .entry(peer_id.to_string())
            .or_default();
        *unread = unread.saturating_add(1);
    }
    state.open_dm_tab(peer_id);
    msg
}

/// Pure: check if a receipt is for a DM message already seen in this session.
pub(super) fn is_dm_receipt(state: &AppState, ack_for: &str) -> bool {
    state.dm_message_ids.values().any(|ids| {
        ids.iter()
            .any(|id| id.as_ref().is_some_and(|v| v == ack_for))
    })
}

/// Resolve a receipt's kind from the DB first, then from live session state.
///
/// A receipt can arrive for a message sent in an earlier session, before any DM
/// transcript was loaded. The DB knows the difference between an outgoing DM
/// and a broadcast; in-memory ids are only a fallback for a message that has
/// not been persisted yet (or when the DB is unavailable).
pub(super) fn resolve_receipt_is_dm(state: &AppState, ack_for: &str) -> bool {
    match p2p_app::messages::message_is_dm(ack_for) {
        Ok(Some(is_dm)) => is_dm,
        Ok(None) | Err(_) => is_dm_receipt(state, ack_for),
    }
}

/// Pure state mutation for receipts
pub(super) fn apply_receipt_to_state(
    state: &mut AppState,
    ack_for: &str,
    peer_id: &str,
    at: f64,
    is_dm: bool,
) {
    if is_dm {
        state
            .dm_receipts
            .insert(ack_for.to_string(), (peer_id.to_string(), at));
        // Mark the matching DM transcript row as confirmed (parity with
        // Flutter's `Icons.done_all` on outgoing messages).
        for (conv_peer, ids) in &state.dm_message_ids {
            if let Some(idx) = ids.iter().position(|id| id.as_deref() == Some(ack_for))
                && let Some(msgs) = state.dm_messages.get_mut(conv_peer)
                && let Some(line) = msgs.get_mut(idx)
                && !line.starts_with("✓ ")
            {
                *line = format!("✓ {line}");
            }
        }
    } else {
        // Mark the matching broadcast transcript row as confirmed.
        if let Some(idx) = state
            .message_ids
            .iter()
            .position(|id| id.as_deref() == Some(ack_for))
            && let Some(msg) = state.messages.get_mut(idx)
            && !msg.text.starts_with("✓ ")
        {
            msg.text = format!("✓ {}", msg.text);
        }
    }
    state
        .broadcast_receipts
        .entry(ack_for.to_string())
        .or_default()
        .insert(peer_id.to_string(), at);
}

/// Pure state mutation for incoming group messages.
///
/// Group messages are persisted centrally by the swarm handler before the
/// event is sent, so the DB is the source of truth for history. Live messages
/// are appended on top only while the group's chat tab is open; a closed chat
/// re-loads from the DB when it is opened (no duplicate re-deliveries).
pub(super) fn apply_group_message_to_state(
    state: &mut AppState,
    group_id: &str,
    content: &str,
    peer_id: &str,
    msg_id: Option<String>,
    reply_to: Option<&p2p_app::ReplyRef>,
) {
    if state.dynamic_tabs.get_group_tab(group_id).is_none() {
        return;
    }
    let ts = p2p_app::format_now();
    let sender = p2p_app::transcript::sender_tag(
        None,
        Some(peer_id),
        &state.local_nicknames,
        &state.received_nicknames,
        &state.own_nickname,
    );
    let msg = p2p_app::transcript::render(&ts, None, &sender, content, reply_to);
    let group_msgs = state
        .group_messages
        .entry(group_id.to_string())
        .or_default();
    group_msgs.push_back(msg);
    trim_history(group_msgs, MAX_MESSAGE_HISTORY);
    state
        .group_message_ids
        .entry(group_id.to_string())
        .or_default()
        .push_back(msg_id);
    state
        .group_message_db_ids
        .entry(group_id.to_string())
        .or_default()
        .push_back(None);
    state
        .group_message_peer_ids
        .entry(group_id.to_string())
        .or_default()
        .push_back(Some(peer_id.to_string()));
    if let Some(ids) = state.group_message_ids.get_mut(group_id) {
        trim_history(ids, MAX_MESSAGE_HISTORY);
    }
    if let Some(ids) = state.group_message_db_ids.get_mut(group_id) {
        trim_history(ids, MAX_MESSAGE_HISTORY);
    }
    if let Some(ids) = state.group_message_peer_ids.get_mut(group_id) {
        trim_history(ids, MAX_MESSAGE_HISTORY);
    }
    state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::GroupChat(
        group_id.to_string(),
    ));
    // Flutter's `scrollToBottom` follows the tail only while `atBottom`; a
    // reader who scrolled up must keep their position and be offered the
    // unread banner. Auto-scroll rendering already follows the tail without a
    // state write, so forcing `(len, true)` here would only yank that reader.
    if is_scrolled_up(&state.group_scroll_state, group_id) {
        let unread = state
            .group_unread_count
            .entry(group_id.to_string())
            .or_default();
        *unread = unread.saturating_add(1);
    }
}

/// State mutation: increment connected peer count. Returns new count.
pub(super) const fn apply_peer_connected_count(state: &mut AppState) -> usize {
    state.concurrent_peers = state.concurrent_peers.saturating_add(1);
    state.concurrent_peers
}

/// State mutation on a peer connection: persist the peer with a fresh last-seen,
/// add-or-refresh the in-memory list record, and mark it as currently connected.
///
/// The last-seen refresh matches Flutter, which reloads peers whenever a peer
/// connects, so a stale DB timestamp is never shown as "last seen" after a
/// reconnect to a peer that is already in the in-memory list.
pub(super) fn apply_peer_connected_state(state: &mut AppState, peer_id: &str) {
    let now = chrono::Utc::now().naive_utc();
    if let Ok(peer) = p2p_app::save_peer(peer_id, &[]) {
        if state.peers.iter().any(|p| p.peer_id == peer_id) {
            upsert_peer_last_seen(state, peer_id, now);
        } else {
            let first_seen = p2p_app::format_peer_datetime(peer.first_seen);
            let last_seen = p2p_app::format_peer_datetime(peer.last_seen);
            add_peer_to_state_list(state, peer_id, &first_seen, &last_seen);
        }
        state.resort_peers();
    }
    state.connected.on_peer_connected(peer_id.to_string());
    state.clamp_share_peer_selection();
}

/// State mutation: add peer to peer list and re-sort.
///
/// This install's own device is never a row: its `peers` record exists only for
/// the device-binding foreign key.
pub(super) fn add_peer_to_state_list(
    state: &mut AppState,
    peer_id: &str,
    first_seen: &str,
    last_seen: &str,
) {
    if peer_id == state.local_peer_id {
        return;
    }
    state.peers.push_back(PeerRecord {
        peer_id: peer_id.to_string(),
        first_seen: first_seen.to_string(),
        last_seen: last_seen.to_string(),
    });
    state.resort_peers();
}

/// State mutation: decrement connected peer count. Returns new count.
pub(super) const fn apply_peer_disconnected_count(state: &mut AppState) -> usize {
    state.concurrent_peers = state.concurrent_peers.saturating_sub(1);
    state.concurrent_peers
}

#[cfg(feature = "mdns")]
pub(super) fn apply_peer_discovered_state(state: &mut AppState, peer_id: &str) {
    if !state.peers.iter().any(|p| p.peer_id == peer_id) {
        let now = p2p_app::now_timestamp();
        add_peer_to_state_list(state, peer_id, &now, &now);
    }
}

/// Build a notification for an incoming user message and queue it for the
/// render loop, unless its conversation is already the active tab (US-028).
/// Rust owns the policy and display text via [`p2p_app::notifications`]; the
/// TUI only decides focus and writes the terminal escape sequence.
pub(super) fn queue_notification(
    s: &mut AppState,
    event_type: &str,
    peer_id: &str,
    nickname: Option<&str>,
    content: &str,
    group_id: Option<&str>,
) {
    let Some(notification) =
        p2p_app::notifications::for_message(event_type, peer_id, nickname, content, group_id)
    else {
        return;
    };
    if s.active_conversation_key().as_deref() == Some(notification.conversation_key.as_str()) {
        return;
    }
    s.pending_notifications.push(notification);
}

pub(super) fn note_received_nickname(s: &mut AppState, peer_id: &str, nickname: &str) {
    if p2p_app::nickname::validate_nickname(nickname) {
        s.received_nicknames
            .insert(peer_id.to_string(), nickname.to_string());
        let _ = p2p_app::record_peer_received_name_change(peer_id, nickname);
    }
}

/// Route one inbound chat message into TUI state (and the DB). `is_direct`
/// selects a DM vs a broadcast; an empty-content message that only carries a
/// nickname is treated as a pure nickname update.
pub(super) fn handle_incoming_message(
    s: &mut AppState,
    msg: p2p_app::MessageEvent,
    is_direct: bool,
) {
    let nickname_only = msg.is_nickname_only();
    let p2p_app::MessageEvent {
        content,
        peer_id,
        latency,
        nickname,
        msg_id,
        attachment,
        reply_to,
        encrypted,
    } = msg;
    if let Some(n) = nickname.as_deref() {
        note_received_nickname(s, &peer_id, n);
    }
    if nickname_only {
        upsert_peer_last_seen(s, &peer_id, chrono::Utc::now().naive_utc());
        s.resort_peers();
        return;
    }
    let sender_display =
        p2p_app::peer_display_name(&peer_id, &s.local_nicknames, &s.received_nicknames);
    let body = p2p_app::e2e::mark_encrypted(
        p2p_app::files::render_message_body(&content, attachment.as_ref()),
        encrypted,
    );
    // Queue the notification while `nickname` is still borrowed — it is moved
    // into `meta` below. The chat conversation on screen is suppressed in the
    // helper via the active tab's focus key.
    queue_notification(
        s,
        if is_direct { "dm" } else { "broadcast" },
        &peer_id,
        nickname.as_deref(),
        &content,
        None,
    );
    let msg_id_for_db = msg_id.clone();
    if is_direct {
        apply_dm_to_state(
            s,
            &body,
            &peer_id,
            latency.as_deref(),
            msg_id,
            reply_to.as_ref(),
        );
    } else {
        apply_broadcast_to_state(
            s,
            &body,
            &peer_id,
            latency.as_deref(),
            msg_id,
            reply_to.as_ref(),
        );
    }
    p2plog_debug(format!(
        "{} from {sender_display}: {content}",
        if is_direct { "DM" } else { "Broadcast" }
    ));
    let meta = p2p_app::MessageMeta {
        sender_nickname: nickname,
        msg_id: msg_id_for_db,
        sent_at: None,
        attachment,
        reply_to,
        encrypted,
    };
    let saved = p2p_app::save_message_with_meta(
        &content,
        Some(&peer_id),
        &s.topic_str,
        is_direct,
        is_direct.then_some(&peer_id),
        meta,
    );
    match saved {
        Ok(_) if !is_direct && s.auto_scroll.chat => s.mark_broadcast_viewed(),
        Ok(_) => {}
        Err(e) => p2plog_debug(format!("Failed to save: {e}")),
    }
    upsert_peer_last_seen(s, &peer_id, chrono::Utc::now().naive_utc());
    // The Contacts rows carry last-seen too; rebuild and re-sort so an incoming
    // message moves its sender to the top of the Contacts tab immediately, the
    // same way a connection refresh already does.
    s.resort_peers();
}
