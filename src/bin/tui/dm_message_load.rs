use super::state::{AppState, trim_history};
use p2p_app::p2plog_debug;
use p2p_app::types::MAX_DM_HISTORY;
use std::collections::{HashMap, HashSet, VecDeque};

type FormattedDmMessages = (
    VecDeque<String>,
    VecDeque<Option<String>>,
    VecDeque<Option<i32>>,
);

/// Pure: formats DB messages into display-ready strings for a DM chat.
///
/// `load_direct_messages` returns chronological (oldest-first) rows, so they are
/// pushed in order — live DMs are appended with `push_back` too, keeping one
/// oldest→newest transcript across reloads and live updates. (By contrast the
/// broadcast/group loaders return newest-first and their formatters reverse.)
/// Separated from the DB call so it can be unit-tested without a database.
pub(super) fn format_dm_messages_from_db(
    db_messages: &[p2p_app::generated::models_queryable::Message],
    self_nick_for_peer: &str,
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
) -> FormattedDmMessages {
    let mut messages = VecDeque::new();
    let mut message_ids = VecDeque::new();
    let mut message_db_ids = VecDeque::new();
    for msg in db_messages {
        let ts = p2p_app::format_peer_datetime(msg.created_at);
        let sender = p2p_app::transcript::sender_tag(
            msg.sender_nickname.as_deref(),
            msg.peer_id.as_deref(),
            local_nicknames,
            received_nicknames,
            self_nick_for_peer,
        );
        let body = p2p_app::files::render_stored_display_body(
            &msg.content,
            msg.attachment_json.as_deref(),
            msg.edited_at.is_some(),
        );
        // The live path marks a sealed DM at the body; the persisted flag must
        // make a reload (or a restart) render the same line.
        let body = p2p_app::e2e::mark_encrypted(body, msg.encrypted != 0);
        let reply = msg
            .reply_to_json
            .as_deref()
            .and_then(p2p_app::reply::decode);
        messages.push_back(p2p_app::transcript::render(
            &ts,
            None,
            &sender,
            &body,
            reply.as_ref(),
        ));
        message_ids.push_back(msg.msg_id.clone());
        message_db_ids.push_back((msg.sent == 1).then_some(msg.id));
    }
    (messages, message_ids, message_db_ids)
}

/// Merge live rows that arrived before the DB snapshot into the loaded history.
///
/// The DB is authoritative: a live row whose wire id is already in the snapshot
/// is dropped so a message received just before opening the tab is not shown
/// twice. Live rows without a wire id are nickname-only/control DMs, which never
/// enter the transcript. Order stays oldest→newest: DB rows first, then any
/// live row the snapshot did not contain.
pub(super) fn merge_dm_history(
    db: FormattedDmMessages,
    live: FormattedDmMessages,
) -> FormattedDmMessages {
    let (mut messages, mut ids, mut db_ids) = db;
    let (live_messages, live_ids, live_db_ids) = live;
    let db_wire_ids: HashSet<String> = ids.iter().flatten().cloned().collect();
    for ((text, wire_id), db_id) in live_messages.into_iter().zip(live_ids).zip(live_db_ids) {
        let Some(wire_id) = wire_id else {
            continue;
        };
        if db_wire_ids.contains(wire_id.as_str()) {
            continue;
        }
        messages.push_back(text);
        ids.push_back(Some(wire_id));
        db_ids.push_back(db_id);
    }
    trim_history(&mut messages, MAX_DM_HISTORY);
    trim_history(&mut ids, MAX_DM_HISTORY);
    trim_history(&mut db_ids, MAX_DM_HISTORY);
    (messages, ids, db_ids)
}

/// Loads DM messages from database for a peer
pub fn load_dm_messages(state: &mut AppState, peer_id: &str) {
    if state.dm_history_loaded.contains(peer_id) {
        // A transcript opened before the DB-id queues existed (or seeded by a
        // test helper) must still be aligned: unknown rows are not deletable.
        let msg_count = state.dm_messages.get(peer_id).map_or(0, VecDeque::len);
        let ids = state
            .dm_message_db_ids
            .entry(peer_id.to_string())
            .or_default();
        let original_len = ids.len();
        while ids.len() < msg_count {
            ids.push_back(None);
        }
        trim_history(ids, MAX_DM_HISTORY);
        if ids.len() != original_len {
            state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(
                peer_id.to_string(),
            ));
        }
        if !state.dm_scroll_state.contains_key(peer_id) {
            state
                .dm_scroll_state
                .insert(peer_id.to_string(), (msg_count, true));
        }
        return;
    }
    let Ok(db_messages) = p2p_app::load_direct_messages(peer_id, MAX_DM_HISTORY) else {
        return;
    };
    let self_nick_for_peer = state
        .self_nicknames_for_peers
        .get(peer_id)
        .cloned()
        .unwrap_or_else(|| state.own_nickname.clone());
    let from_db = format_dm_messages_from_db(
        &db_messages,
        &self_nick_for_peer,
        &state.local_nicknames,
        &state.received_nicknames,
    );
    // A live DM may have populated the queues before the tab was opened. Take
    // them only after the DB query succeeded so a failed load cannot lose them.
    let live = (
        state.dm_messages.remove(peer_id).unwrap_or_default(),
        state.dm_message_ids.remove(peer_id).unwrap_or_default(),
        state.dm_message_db_ids.remove(peer_id).unwrap_or_default(),
    );
    let (messages, message_ids, message_db_ids) = merge_dm_history(from_db, live);
    p2p_app::reactions::hydrate_into(&mut state.reactions, message_ids.iter().cloned());
    state.dm_history_loaded.insert(peer_id.to_string());
    state.dm_messages.insert(peer_id.to_string(), messages);
    state
        .dm_message_ids
        .insert(peer_id.to_string(), message_ids);
    state
        .dm_message_db_ids
        .insert(peer_id.to_string(), message_db_ids);
    state
        .invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::Direct(peer_id.to_string()));
    let msg_count = state.dm_messages.get(peer_id).map_or(0, VecDeque::len);
    state
        .dm_scroll_state
        .entry(peer_id.to_string())
        .or_insert((msg_count, true));
    p2plog_debug(format!("Loaded {msg_count} DM messages for {peer_id}"));
}
