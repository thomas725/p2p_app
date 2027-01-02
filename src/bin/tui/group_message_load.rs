use super::state::AppState;
use p2p_app::p2plog_debug;
use p2p_app::types::MAX_MESSAGE_HISTORY;
use std::collections::{HashMap, VecDeque};

type FormattedGroupMessages = (
    VecDeque<String>,
    VecDeque<Option<String>>,
    VecDeque<Option<String>>,
    VecDeque<Option<i32>>,
);

/// Pure: formats DB messages into display-ready strings for a group chat.
///
/// The database returns newest-first; we reverse to chronological order.
pub(super) fn format_group_messages_from_db(
    db_messages: &[p2p_app::generated::models_queryable::GroupMessage],
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
    own_nickname: &str,
) -> FormattedGroupMessages {
    let mut messages = VecDeque::new();
    let mut message_ids = VecDeque::new();
    let mut peer_ids = VecDeque::new();
    let mut message_db_ids = VecDeque::new();
    for msg in db_messages.iter().rev() {
        let ts = p2p_app::format_peer_datetime(msg.created_at);
        let sender = p2p_app::transcript::sender_tag(
            msg.sender_nickname.as_deref(),
            msg.peer_id.as_deref(),
            local_nicknames,
            received_nicknames,
            own_nickname,
        );
        let body = p2p_app::files::render_stored_display_body(
            &msg.content,
            msg.attachment_json.as_deref(),
            msg.edited_at.is_some(),
        );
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
        peer_ids.push_back(msg.peer_id.clone());
        message_db_ids.push_back((msg.sent == 1).then_some(msg.id));
    }
    (messages, message_ids, peer_ids, message_db_ids)
}

/// Load a group's message history from the database into state.
///
/// The database is the single source of truth for incoming group messages (the
/// swarm handler persists them centrally), so opening a chat always reloads the
/// map from the DB; live messages are then appended on top while the tab stays
/// open. Replacing on every open avoids duplicate re-deliveries.
pub fn load_group_messages_for(state: &mut AppState, group_id: &str) {
    if let Ok(db_messages) = p2p_app::groups::load_group_messages(group_id, MAX_MESSAGE_HISTORY) {
        let (messages, message_ids, peer_ids, message_db_ids) = format_group_messages_from_db(
            &db_messages,
            &state.local_nicknames,
            &state.received_nicknames,
            &state.own_nickname,
        );
        p2p_app::reactions::hydrate_into(&mut state.reactions, message_ids.iter().cloned());
        // Opening a group replaces every aligned queue, so a reloaded history
        // never mixes stale ids with the fresh rows (US-005).
        state.group_messages.insert(group_id.to_string(), messages);
        state
            .group_message_ids
            .insert(group_id.to_string(), message_ids);
        state
            .group_message_db_ids
            .insert(group_id.to_string(), message_db_ids);
        state
            .group_message_device_ids
            .insert(group_id.to_string(), peer_ids);
        state.invalidate_rendered_selection(&p2p_app::tui_tabs::TabContent::GroupChat(
            group_id.to_string(),
        ));
        let msg_count = db_messages.len();
        state
            .group_scroll_state
            .insert(group_id.to_string(), (msg_count, true));
        p2plog_debug(format!("Loaded {msg_count} messages for group {group_id}"));
    }
}
