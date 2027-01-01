//! Message-history search state (Ctrl+F on chat tabs).
//!
//! The SQL lives in the canonical stores (`p2p_app::messages::search_chat_rows`
//! and `p2p_app::groups::search_group_messages`); this module owns the TUI
//! state machine: the query editor (`InputMode::SearchingMessages`), the
//! result overlay with its `j`/`k` cursor, and the jump that re-uses the
//! per-conversation `MessageSelection` anchor so a hit targets the exact
//! transcript row it came from. Hit lines are formatted by the canonical
//! transcript rules (`transcript::sender_tag`/`render`) — never hand-built
//! here.

use std::collections::HashMap;

use p2p_app::tui_tabs::TabContent;
use ratatui_textarea::TextArea;

use super::{AppState, MessageSelection};

/// One search hit: the formatted result line plus the anchor that selects the
/// same row in the live transcript.
pub struct MessageSearchHit {
    /// Selection anchor for the matched row (`None` when the row cannot be
    /// anchored: no wire id and not a sent DB row).
    pub anchor: Option<MessageSelection>,
    /// Canonical transcript line for the matched row.
    pub line: String,
}

/// Active message-search results overlay. The query editor is a separate
/// phase (`InputMode::SearchingMessages`); this is what remains afterwards.
pub struct MessageSearchState {
    /// The query that produced `hits` (shown in the overlay title).
    pub query: String,
    /// Hits, oldest-first like the transcript.
    pub hits: Vec<MessageSearchHit>,
    /// Highlighted hit (`j`/`k`/arrows move it, Enter jumps to it).
    pub cursor: usize,
}

/// Pure: format broadcast/DM search rows into result lines.
///
/// Mirrors `format_dm_messages_from_db` (same sender-tag rule, stored-body
/// hydration, `[e2e]` marker) so a hit renders exactly like the transcript row
/// it jumps to. Separated from the DB call so it can be unit-tested without a
/// database.
pub(super) fn format_message_hits(
    rows: &[p2p_app::generated::models_queryable::Message],
    self_label: &str,
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
) -> Vec<MessageSearchHit> {
    rows.iter()
        .map(|row| {
            let ts = p2p_app::format_peer_datetime(row.created_at);
            let sender = p2p_app::transcript::sender_tag(
                row.sender_nickname.as_deref(),
                row.peer_id.as_deref(),
                local_nicknames,
                received_nicknames,
                self_label,
            );
            let body = p2p_app::e2e::mark_encrypted(
                p2p_app::files::render_stored_display_body(
                    &row.content,
                    row.attachment_json.as_deref(),
                    row.edited_at.is_some(),
                ),
                row.encrypted != 0,
            );
            let reply = row
                .reply_to_json
                .as_deref()
                .and_then(p2p_app::reply::decode);
            MessageSearchHit {
                anchor: row_anchor(row.msg_id.as_deref(), row.sent == 1, row.id),
                line: p2p_app::transcript::render(&ts, None, &sender, &body, reply.as_ref()),
            }
        })
        .collect()
}

/// Pure: format group search rows into result lines (same rules as
/// [`format_message_hits`]).
pub(super) fn format_group_message_hits(
    rows: &[p2p_app::generated::models_queryable::GroupMessage],
    self_label: &str,
    local_nicknames: &HashMap<String, String>,
    received_nicknames: &HashMap<String, String>,
) -> Vec<MessageSearchHit> {
    rows.iter()
        .map(|row| {
            let ts = p2p_app::format_peer_datetime(row.created_at);
            let sender = p2p_app::transcript::sender_tag(
                row.sender_nickname.as_deref(),
                row.peer_id.as_deref(),
                local_nicknames,
                received_nicknames,
                self_label,
            );
            let body = p2p_app::files::render_stored_display_body(
                &row.content,
                row.attachment_json.as_deref(),
                row.edited_at.is_some(),
            );
            let reply = row
                .reply_to_json
                .as_deref()
                .and_then(p2p_app::reply::decode);
            MessageSearchHit {
                anchor: row_anchor(row.msg_id.as_deref(), row.sent == 1, row.id),
                line: p2p_app::transcript::render(&ts, None, &sender, &body, reply.as_ref()),
            }
        })
        .collect()
}

/// Selection anchor for a stored row: the wire id wins, a sent row falls back
/// to its DB id, and anything else (an incoming row that was never given a
/// wire id) cannot be anchored — the transcript's db-id list only tracks sent
/// rows, so a jump would target nothing.
fn row_anchor(msg_id: Option<&str>, sent: bool, db_id: i32) -> Option<MessageSelection> {
    if let Some(id) = msg_id.filter(|id| !id.trim().is_empty()) {
        return Some(MessageSelection::WireId(id.to_string()));
    }
    if sent {
        return Some(MessageSelection::DbId(db_id));
    }
    None
}

impl AppState {
    /// True while the shared text input captures a message-search query.
    pub const fn is_searching_messages(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::SearchingMessages)
    }

    /// Open the message-search query box on a chat tab (Ctrl+F). Any previous
    /// result overlay is dropped: a new search replaces it.
    pub fn begin_message_search(&mut self) {
        self.input_mode = p2p_app::InputMode::SearchingMessages;
        self.message_search = None;
        self.chat_input = TextArea::default();
    }

    /// Cancel the query box (Esc): back to plain chat, nothing searched.
    pub fn cancel_message_search_editor(&mut self) {
        if !self.is_searching_messages() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
    }

    /// Close the results overlay (Esc while it is shown, or a jump).
    pub fn close_message_search(&mut self) -> bool {
        self.message_search.take().is_some()
    }

    /// Run the search for `tab`'s conversation and show the results overlay.
    ///
    /// An empty query keeps any previous overlay (opening the box and
    /// confirming with no text is a no-op, not a "match everything").
    pub fn submit_message_search(&mut self, tab: &TabContent) {
        if !self.is_searching_messages() {
            return;
        }
        let query = self.chat_input.lines().join("\n");
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
        if query.trim().is_empty() {
            return;
        }
        let hits = self.query_message_hits(tab, &query);
        let cursor = hits.len().saturating_sub(1);
        self.message_search = Some(MessageSearchState {
            query,
            hits,
            cursor,
        });
    }

    /// Query the canonical store for `tab`'s conversation and format the hits.
    fn query_message_hits(&self, tab: &TabContent, query: &str) -> Vec<MessageSearchHit> {
        use p2p_app::types::MAX_MESSAGE_HISTORY;
        match tab {
            TabContent::Chat => {
                let Ok(rows) = p2p_app::messages::search_chat_rows(
                    p2p_app::messages::ChatSearchScope::Broadcast,
                    query,
                    MAX_MESSAGE_HISTORY,
                ) else {
                    return Vec::new();
                };
                format_message_hits(
                    &rows,
                    &self.own_nickname,
                    &self.local_nicknames,
                    &self.received_nicknames,
                )
            }
            TabContent::Direct(peer_id) => {
                let Ok(rows) = p2p_app::messages::search_chat_rows(
                    p2p_app::messages::ChatSearchScope::Direct(peer_id),
                    query,
                    MAX_MESSAGE_HISTORY,
                ) else {
                    return Vec::new();
                };
                let self_label = self
                    .self_nicknames_for_peers
                    .get(peer_id)
                    .cloned()
                    .unwrap_or_else(|| self.own_nickname.clone());
                format_message_hits(
                    &rows,
                    &self_label,
                    &self.local_nicknames,
                    &self.received_nicknames,
                )
            }
            TabContent::GroupChat(group_id) => {
                let Ok(rows) =
                    p2p_app::groups::search_group_messages(group_id, query, MAX_MESSAGE_HISTORY)
                else {
                    return Vec::new();
                };
                format_group_message_hits(
                    &rows,
                    &self.own_nickname,
                    &self.local_nicknames,
                    &self.received_nicknames,
                )
            }
            _ => Vec::new(),
        }
    }

    /// Move the result cursor by `delta` rows, clamped at both ends.
    pub fn move_message_search_cursor(&mut self, delta: isize) -> bool {
        let Some(search) = self.message_search.as_mut() else {
            return false;
        };
        let last = search.hits.len().saturating_sub(1);
        let next = if delta < 0 {
            search.cursor.saturating_sub(delta.unsigned_abs())
        } else {
            search.cursor.saturating_add(delta.unsigned_abs())
        }
        .min(last);
        if next == search.cursor {
            return false;
        }
        search.cursor = next;
        true
    }

    /// Jump the conversation's message selection to the highlighted hit.
    ///
    /// Returns `false` when there is no overlay, the hit has no anchor (a
    /// stored row without a wire id that was never sent) or the tab has no
    /// conversation key. The caller reveals the selection.
    pub fn jump_to_message_search_hit(&mut self, tab: &TabContent) -> bool {
        let Some(search) = self.message_search.as_ref() else {
            return false;
        };
        let Some(hit) = search.hits.get(search.cursor) else {
            return false;
        };
        let Some(anchor) = hit.anchor.clone() else {
            return false;
        };
        let Some(key) = Self::conversation_key(tab) else {
            return false;
        };
        self.message_selection.insert(key, anchor);
        true
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/unit_bin_tui_message_search.rs"]
mod tests;
