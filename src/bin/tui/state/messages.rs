//! Broadcast history rendering: hydrate DB rows into display-ready lines.
//!
//! Extracted from `state.rs`: formatting DB broadcast messages into the aligned
//! (lines, wire ids, DB ids) queues. Pure transformation; no DB writes here.

use std::collections::{HashMap, VecDeque};

type FormattedMessages = (
    VecDeque<p2p_app::DisplayMessage>,
    VecDeque<Option<String>>,
    VecDeque<Option<i32>>,
);

/// Pure: formats DB messages into display-ready rows plus their aligned wire
/// IDs and DB row IDs (`Some` only when the row is one we sent, US-005).
///
/// Separated from the DB call so it can be unit-tested without a database.
pub fn format_messages_from_db(
    db_messages: &[p2p_app::generated::models_queryable::Message],
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
    own_nickname: &str,
) -> FormattedMessages {
    let mut messages = VecDeque::new();
    let mut message_ids = VecDeque::new();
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
        messages.push_back(p2p_app::DisplayMessage {
            text: p2p_app::transcript::render(&ts, None, &sender, &body, reply.as_ref()),
            sender_peer_id: msg.peer_id.clone(),
        });
        message_ids.push_back(msg.msg_id.clone());
        message_db_ids.push_back((msg.sent == 1).then_some(msg.id));
    }
    (messages, message_ids, message_db_ids)
}

pub fn load_and_format_messages(
    topic_str: &str,
    max_messages: usize,
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
    own_nickname: &str,
) -> FormattedMessages {
    p2p_app::load_messages(topic_str, max_messages).map_or_else(
        |_| {
            p2p_app::p2plog_debug("Failed to load messages from database");
            (VecDeque::new(), VecDeque::new(), VecDeque::new())
        },
        |db_messages| {
            format_messages_from_db(
                &db_messages,
                local_nicknames,
                received_nicknames,
                own_nickname,
            )
        },
    )
}
