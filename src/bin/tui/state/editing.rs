//! In-memory transcript mutation after a delete or local edit.
//!
//! Extracted from `state.rs`: removing a tombstoned row from the aligned
//! queues and refreshing a row's rendered line after an edit. Policy (which
//! rows are deletable) stays in the core; this only keeps the TUI's view in
//! sync with what the DB already recorded.

use super::AppState;
use p2p_app::tui_tabs::TabContent;
use std::collections::VecDeque;

/// Position of a specific DB id in an aligned queue (newest wins).
fn index_of_db_id(ids: &VecDeque<Option<i32>>, id: i32) -> Option<usize> {
    ids.iter().rposition(|slot| *slot == Some(id))
}

impl AppState {
    /// Remove a tombstoned row from the aligned queues. Returns false
    /// (leaving state untouched) if the row is no longer present.
    pub fn remove_deleted_message(&mut self, prompt: &super::DeleteMessagePrompt) -> bool {
        match &prompt.tab_content {
            TabContent::Chat => {
                let Some(idx) = index_of_db_id(&self.message_db_ids, prompt.message_id) else {
                    return false;
                };
                let _ = self.message_db_ids.remove(idx);
                let _ = self.message_ids.remove(idx);
                let _ = self.messages.remove(idx);
                self.chat_scroll_offset = self.chat_scroll_offset.min(self.messages.len());
                self.invalidate_rendered_selection(&TabContent::Chat);
                true
            }
            TabContent::Direct(peer_id) => {
                let Some(ids) = self.dm_message_db_ids.get_mut(peer_id) else {
                    return false;
                };
                let Some(idx) = index_of_db_id(ids, prompt.message_id) else {
                    return false;
                };
                let _ = ids.remove(idx);
                if let Some(ids) = self.dm_message_ids.get_mut(peer_id) {
                    let _ = ids.remove(idx);
                }
                if let Some(msgs) = self.dm_messages.get_mut(peer_id) {
                    let _ = msgs.remove(idx);
                    if let Some(offset) = self.dm_scroll_state.get_mut(peer_id) {
                        offset.0 = offset.0.min(msgs.len());
                    }
                }
                self.invalidate_rendered_selection(&TabContent::Direct(peer_id.clone()));
                true
            }
            TabContent::GroupChat(group_id) => {
                let Some(ids) = self.group_message_db_ids.get_mut(group_id) else {
                    return false;
                };
                let Some(idx) = index_of_db_id(ids, prompt.message_id) else {
                    return false;
                };
                let _ = ids.remove(idx);
                if let Some(ids) = self.group_message_ids.get_mut(group_id) {
                    let _ = ids.remove(idx);
                }
                if let Some(msgs) = self.group_messages.get_mut(group_id) {
                    let _ = msgs.remove(idx);
                }
                if let Some(ids) = self.group_message_device_ids.get_mut(group_id) {
                    let _ = ids.remove(idx);
                }
                if let Some(msgs) = self.group_messages.get(group_id)
                    && let Some(scroll) = self.group_scroll_state.get_mut(group_id)
                {
                    scroll.0 = scroll.0.min(msgs.len());
                }
                self.invalidate_rendered_selection(&TabContent::GroupChat(group_id.clone()));
                true
            }
            _ => false,
        }
    }

    /// Refresh the prompted row's in-memory line after a successful local edit.
    /// The replacement is re-rendered from the DB row (text + attachment chip +
    /// marker), so it matches the next reload exactly. Returns false (leaving
    /// state untouched) if the row is no longer loaded.
    pub fn replace_edited_message(
        &mut self,
        prompt: &super::EditMessagePrompt,
        content: &str,
    ) -> bool {
        let rendered = if prompt.is_group {
            p2p_app::groups::group_message_display_body(prompt.message_id)
        } else {
            p2p_app::messages::message_display_body(prompt.message_id)
        }
        .ok()
        .flatten()
        .unwrap_or_else(|| p2p_app::fmt::with_edited_marker(content));
        let replace = |line: &str| p2p_app::reply::with_body(line, &rendered);
        match &prompt.tab_content {
            TabContent::Chat => {
                let Some(idx) = index_of_db_id(&self.message_db_ids, prompt.message_id) else {
                    return false;
                };
                if let Some(line) = self.messages.get_mut(idx) {
                    let old = line.text.clone();
                    line.text = replace(&old);
                }
                self.invalidate_rendered_selection(&TabContent::Chat);
                true
            }
            TabContent::Direct(peer_id) => {
                let Some(idx) = self
                    .dm_message_db_ids
                    .get(peer_id)
                    .and_then(|ids| index_of_db_id(ids, prompt.message_id))
                else {
                    return false;
                };
                if let Some(msgs) = self.dm_messages.get_mut(peer_id)
                    && let Some(line) = msgs.get_mut(idx)
                {
                    let old = line.clone();
                    *line = replace(&old);
                }
                self.invalidate_rendered_selection(&TabContent::Direct(peer_id.clone()));
                true
            }
            TabContent::GroupChat(group_id) => {
                let Some(idx) = self
                    .group_message_db_ids
                    .get(group_id)
                    .and_then(|ids| index_of_db_id(ids, prompt.message_id))
                else {
                    return false;
                };
                if let Some(msgs) = self.group_messages.get_mut(group_id)
                    && let Some(line) = msgs.get_mut(idx)
                {
                    let old = line.clone();
                    *line = replace(&old);
                }
                self.invalidate_rendered_selection(&TabContent::GroupChat(group_id.clone()));
                true
            }
            _ => false,
        }
    }
}
