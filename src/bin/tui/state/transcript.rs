//! Transcript selection, message targets and reply drafts.
//!
//! Extracted from `state.rs`: the cursor/target/reply helpers all resolve the
//! same three aligned queues (rendered lines, wire ids, DB row ids) for the
//! active conversation. They only move TUI view state; persistence stays in
//! the core, and `p2p_app::reply` owns the wire shape of a draft.

use super::{AppState, MessageSelection};
use std::collections::VecDeque;

/// Index + DB id of the newest outgoing row in an aligned id queue.
fn last_sent_db_id(ids: &VecDeque<Option<i32>>) -> Option<(usize, i32)> {
    ids.iter()
        .enumerate()
        .rev()
        .find_map(|(idx, id)| id.map(|id| (idx, id)))
}

/// Short single-line preview for a confirmation popup. Quoted headers are
/// skipped so the popup previews the message body, not its reply banner.
fn short_preview(text: &str) -> String {
    let trimmed = text.rsplit('\n').next().unwrap_or(text).trim();
    let mut preview: String = trimmed.chars().take(72).collect();
    if trimmed.chars().count() > 72 {
        preview.push('\u{2026}');
    }
    preview
}

impl AppState {
    /// Wire-id deque aligned with the transcript of `tab`, when it has one.
    fn message_ids_for_tab(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<&std::collections::VecDeque<Option<String>>> {
        use p2p_app::tui_tabs::TabContent;
        match tab {
            TabContent::Chat => Some(&self.message_ids),
            TabContent::Direct(peer_id) => self.dm_message_ids.get(peer_id),
            TabContent::GroupChat(group_id) => self.group_message_ids.get(group_id),
            _ => None,
        }
    }

    /// Wire id of the targeted message with a stable id in `tab` (US-008).
    /// The cursor pins the row; without one the newest replyable row is used.
    #[must_use]
    pub fn target_message_id(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        let ids = self.message_ids_for_tab(tab)?;
        let idx = self.replyable_index(ids, tab)?;
        ids.get(idx)?.as_deref().map(str::to_owned)
    }

    /// Local path of a downloaded attachment in `tab`'s conversation.
    ///
    /// `Ctrl+O` opens this (parity with Flutter's tappable attachment chip).
    /// Transcript lines hold only the rendered chip text (`[file] name (size)`),
    /// not the `file_id`, so the descriptor is resolved from the persisted row
    /// by wire id. With no cursor this scans backwards for the newest row that
    /// actually has an attachment; with a cursor the picked row must itself
    /// carry one, so `Ctrl+O` never opens an unrelated file. Rows without a
    /// stable id (e.g. meshed group messages) have no lookup key and are skipped.
    #[must_use]
    pub fn target_attachment_path(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        fn path_for_id(id: &str) -> Option<String> {
            if id.trim().is_empty() {
                return None;
            }
            let json = p2p_app::files::attachment_json_for_msg_id(id)?;
            let att = p2p_app::files::attachment_from_json(&json)?;
            p2p_app::files::file_path(&att.file_id)
        }

        let ids = self.message_ids_for_tab(tab)?;
        if self.message_selection_index(tab).is_some() {
            let idx = self.target_index(tab)?;
            return path_for_id(ids.get(idx)?.as_deref()?);
        }
        ids.iter()
            .rev()
            .find_map(|id| id.as_deref().and_then(path_for_id))
    }

    /// Canonical map URL of a location message in `tab`'s conversation.
    ///
    /// `Ctrl+G` opens this (parity with Flutter's tappable "Open map" link).
    /// With no cursor this scans backwards for the newest location row; with a
    /// cursor the picked row must itself be a location, so the shortcut never
    /// opens a map from an unrelated message. The URL comes from Rust's parser,
    /// never from a URL typed into chat.
    #[must_use]
    pub fn target_location_url(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        if self.message_selection_index(tab).is_some() {
            let idx = self.target_index(tab)?;
            return self
                .transcript_line(tab, idx)
                .and_then(p2p_app::location::location_url_from_display_line);
        }
        let count = self.transcript_len(tab)?;
        (0..count).rev().find_map(|idx| {
            self.transcript_line(tab, idx)
                .and_then(p2p_app::location::location_url_from_display_line)
        })
    }

    /// The most recent outgoing message in the conversation shown by `tab`,
    /// as `(db_id, short_preview)`; `None` when there is nothing deletable.
    #[must_use]
    pub fn last_sent_message(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<(i32, String)> {
        self.last_sent_message_raw(tab)
            .map(|(id, text)| (id, short_preview(&text)))
    }

    /// The most recent outgoing message with its FULL body, used to pre-fill
    /// the local-edit editor (the delete prompt wants the short preview only).
    #[must_use]
    pub fn last_sent_message_raw(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<(i32, String)> {
        use p2p_app::tui_tabs::TabContent;

        let (id, text) = match tab {
            TabContent::Chat => {
                let (idx, id) = last_sent_db_id(&self.message_db_ids)?;
                (id, self.messages.get(idx).map_or("", |m| m.text.as_str()))
            }
            TabContent::Direct(peer_id) => {
                let (idx, id) = last_sent_db_id(self.dm_message_db_ids.get(peer_id)?)?;
                (
                    id,
                    self.dm_messages
                        .get(peer_id)
                        .and_then(|msgs| msgs.get(idx))
                        .map_or("", String::as_str),
                )
            }
            TabContent::GroupChat(group_id) => {
                let (idx, id) = last_sent_db_id(self.group_message_db_ids.get(group_id)?)?;
                (
                    id,
                    self.group_messages
                        .get(group_id)
                        .and_then(|msgs| msgs.get(idx))
                        .map_or("", String::as_str),
                )
            }
            _ => return None,
        };
        let body = p2p_app::reply::display_body(text);
        Some((id, p2p_app::fmt::without_edited_marker(&body).to_string()))
    }

    /// Outgoing row under an explicit cursor. Unlike [`Self::last_sent_message_raw`]
    /// this never falls back to a different row: the operator picked one, so
    /// edit/delete must not silently act on another message.
    #[must_use]
    pub fn selected_sent_message_raw(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<(i32, String)> {
        use p2p_app::tui_tabs::TabContent;

        let idx = self.message_selection_index(tab)?;
        let (row_id, text) = match tab {
            TabContent::Chat => (
                *self.message_db_ids.get(idx)?,
                self.messages.get(idx).map_or("", |m| m.text.as_str()),
            ),
            TabContent::Direct(peer_id) => (
                *self.dm_message_db_ids.get(peer_id)?.get(idx)?,
                self.dm_messages
                    .get(peer_id)
                    .and_then(|msgs| msgs.get(idx))
                    .map_or("", String::as_str),
            ),
            TabContent::GroupChat(group_id) => (
                *self.group_message_db_ids.get(group_id)?.get(idx)?,
                self.group_messages
                    .get(group_id)
                    .and_then(|msgs| msgs.get(idx))
                    .map_or("", String::as_str),
            ),
            _ => return None,
        };
        let id = row_id?;
        let body = p2p_app::reply::display_body(text);
        Some((id, p2p_app::fmt::without_edited_marker(&body).to_string()))
    }

    /// Sent row the local verbs act on: the cursor's row when armed, otherwise
    /// the newest sent row (the historical default).
    #[must_use]
    pub fn target_sent_message(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<(i32, String)> {
        if self.message_selection_index(tab).is_some() {
            self.selected_sent_message_raw(tab)
                .map(|(id, text)| (id, short_preview(&text)))
        } else {
            self.last_sent_message(tab)
        }
    }

    /// Full-body counterpart of [`Self::target_sent_message`], used to pre-fill
    /// the local-edit editor.
    #[must_use]
    pub fn target_sent_message_raw(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<(i32, String)> {
        if self.message_selection_index(tab).is_some() {
            self.selected_sent_message_raw(tab)
        } else {
            self.last_sent_message_raw(tab)
        }
    }

    /// Notification focus key of the active tab (`broadcast`, `dm:<peer>`,
    /// `group:<id>`), or `None` for tabs without a chat conversation. The
    /// mapping lives with the notification payload so both sides use the same
    /// rule and do not suppress a message that is not on screen (US-028).
    #[must_use]
    pub fn active_conversation_key(&self) -> Option<String> {
        p2p_app::notifications::conversation_key_for_tab(
            &self.dynamic_tabs.tab_index_to_content(self.active_tab),
        )
    }

    /// Key shared by a conversation's reply draft and message cursor (`chat`,
    /// `dm:<peer>` or `group:<id>`). `None` for tabs without a message
    /// composer, so neither piece of state can leak into another conversation.
    #[must_use]
    pub fn conversation_key(tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        use p2p_app::tui_tabs::TabContent;
        match tab {
            TabContent::Chat => Some("chat".to_string()),
            TabContent::Direct(peer_id) => Some(format!("dm:{peer_id}")),
            TabContent::GroupChat(group_id) => Some(format!("group:{group_id}")),
            _ => None,
        }
    }

    /// Drop a rendered-line anchor after its transcript changes.
    ///
    /// Wire and DB anchors keep resolving by identity. A rendered anchor cannot
    /// distinguish an append from a trim once the history cap is reached (the
    /// length stays equal), so any mutation clears it rather than risking a
    /// wrong target. Call this once after each aligned-queue append, reload,
    /// deletion or in-place line replacement.
    pub fn invalidate_rendered_selection(&mut self, tab: &p2p_app::tui_tabs::TabContent) {
        let Some(key) = Self::conversation_key(tab) else {
            return;
        };
        if matches!(
            self.message_selection.get(&key),
            Some(MessageSelection::Rendered { .. })
        ) {
            self.message_selection.remove(&key);
        }
    }

    /// Number of rendered rows in a conversation's transcript.
    fn transcript_len(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<usize> {
        use p2p_app::tui_tabs::TabContent;
        match tab {
            TabContent::Chat => Some(self.messages.len()),
            TabContent::Direct(peer_id) => self.dm_messages.get(peer_id).map(VecDeque::len),
            TabContent::GroupChat(group_id) => self.group_messages.get(group_id).map(VecDeque::len),
            _ => None,
        }
    }

    /// Rendered line of one transcript row.
    fn transcript_line<'a>(
        &'a self,
        tab: &p2p_app::tui_tabs::TabContent,
        index: usize,
    ) -> Option<&'a str> {
        use p2p_app::tui_tabs::TabContent;
        match tab {
            TabContent::Chat => self.messages.get(index).map(|m| m.text.as_str()),
            TabContent::Direct(peer_id) => self
                .dm_messages
                .get(peer_id)?
                .get(index)
                .map(String::as_str),
            TabContent::GroupChat(group_id) => self
                .group_messages
                .get(group_id)?
                .get(index)
                .map(String::as_str),
            _ => None,
        }
    }

    /// DB-row-id deque aligned with `tab`, when it has one.
    fn message_db_ids_for_tab(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<&std::collections::VecDeque<Option<i32>>> {
        use p2p_app::tui_tabs::TabContent;
        match tab {
            TabContent::Chat => Some(&self.message_db_ids),
            TabContent::Direct(peer_id) => self.dm_message_db_ids.get(peer_id),
            TabContent::GroupChat(group_id) => self.group_message_db_ids.get(group_id),
            _ => None,
        }
    }

    /// Stable identity of transcript row `index`, preferring the wire id, then
    /// the DB id, and finally the rendered line with its equal-line ordinal.
    fn selection_anchor(
        &self,
        tab: &p2p_app::tui_tabs::TabContent,
        index: usize,
    ) -> Option<MessageSelection> {
        if let Some(id) = self
            .message_ids_for_tab(tab)
            .and_then(|ids| ids.get(index))
            .and_then(|slot| slot.as_deref())
            .filter(|id| !id.trim().is_empty())
        {
            return Some(MessageSelection::WireId(id.to_string()));
        }
        if let Some(id) = self
            .message_db_ids_for_tab(tab)
            .and_then(|ids| ids.get(index))
            .copied()
            .flatten()
        {
            return Some(MessageSelection::DbId(id));
        }
        let line = self.transcript_line(tab, index)?;
        let occurrence = (0..index)
            .filter(|previous| self.transcript_line(tab, *previous) == Some(line))
            .count();
        Some(MessageSelection::Rendered {
            text: line.to_string(),
            occurrence,
            loaded_len: self.transcript_len(tab)?,
        })
    }

    /// Find the current row by its stable identity. A missing identity means
    /// the row was trimmed or deleted locally; callers then fall back to the
    /// newest row instead of acting on whatever inherited its old index.
    fn resolve_message_selection(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<usize> {
        let key = Self::conversation_key(tab)?;
        let anchor = self.message_selection.get(&key)?;
        let count = self.transcript_len(tab)?;
        match anchor {
            MessageSelection::WireId(id) => self
                .message_ids_for_tab(tab)?
                .iter()
                .position(|slot| slot.as_deref() == Some(id.as_str()))
                .filter(|index| *index < count),
            MessageSelection::DbId(db_id) => self
                .message_db_ids_for_tab(tab)?
                .iter()
                .position(|slot| *slot == Some(*db_id))
                .filter(|index| *index < count),
            MessageSelection::Rendered {
                text,
                occurrence,
                loaded_len,
            } => {
                if *loaded_len != count {
                    return None;
                }
                let mut seen = 0;
                for index in 0..count {
                    if self.transcript_line(tab, index) == Some(text.as_str()) {
                        if seen == *occurrence {
                            return Some(index);
                        }
                        seen = seen.saturating_add(1);
                    }
                }
                None
            }
        }
    }

    /// Row the chat verbs act on: the resolved explicit selection, otherwise
    /// the newest row. Every verb uses this so a reply, reaction, copy, open,
    /// edit or delete can never disagree about which message it targets.
    fn target_index(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<usize> {
        let count = self.transcript_len(tab)?;
        (count > 0).then(|| {
            self.resolve_message_selection(tab)
                .unwrap_or_else(|| count.saturating_sub(1))
        })
    }

    /// Arm the cursor on transcript row `index` (clamped to the conversation).
    /// Returns false for tabs without a transcript, or an empty one.
    pub fn select_message(&mut self, tab: &p2p_app::tui_tabs::TabContent, index: usize) -> bool {
        let Some(key) = Self::conversation_key(tab) else {
            return false;
        };
        let Some(count) = self.transcript_len(tab).filter(|count| *count > 0) else {
            return false;
        };
        let last = count.saturating_sub(1);
        let Some(anchor) = self.selection_anchor(tab, index.min(last)) else {
            return false;
        };
        self.message_selection.insert(key, anchor);
        true
    }

    /// Move the cursor by `delta` rows, starting from the newest when unset.
    /// Both ends clamp: wrapping would jump from the oldest row to an unrelated
    /// newest one on a single `Ctrl+Up` at the top of a transcript.
    pub fn move_message_selection(
        &mut self,
        tab: &p2p_app::tui_tabs::TabContent,
        delta: isize,
    ) -> bool {
        let Some(count) = self.transcript_len(tab).filter(|count| *count > 0) else {
            return false;
        };
        let current = self
            .resolve_message_selection(tab)
            .unwrap_or_else(|| count.saturating_sub(1));
        let step = delta.unsigned_abs();
        let next = if delta < 0 {
            current.saturating_sub(step)
        } else {
            current.saturating_add(step)
        }
        .min(count.saturating_sub(1));
        self.select_message(tab, next)
    }

    /// Drop the cursor for `tab` so verbs return to the newest row.
    pub fn clear_message_selection(&mut self, tab: &p2p_app::tui_tabs::TabContent) -> bool {
        let Some(key) = Self::conversation_key(tab) else {
            return false;
        };
        self.message_selection.remove(&key).is_some()
    }

    /// Resolved explicit cursor for the active conversation, used to highlight
    /// its row. Stale anchors resolve to `None` (never to a reused index).
    #[must_use]
    pub fn message_selection_index(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<usize> {
        self.resolve_message_selection(tab)
    }

    /// Rendered text of the targeted message in a chat tab, if any.
    ///
    /// This is the exact transcript line (time, sender tag, body) the user
    /// sees, so `Ctrl+C` copies the same row that `Ctrl+R`/`Ctrl+Y` target.
    /// Returns an owned string so the caller can queue it while mutating state.
    #[must_use]
    pub fn target_message_line(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        use p2p_app::tui_tabs::TabContent;
        let idx = self.target_index(tab)?;
        let line = match tab {
            TabContent::Chat => self.messages.get(idx).map(|m| m.text.as_str()),
            TabContent::Direct(peer_id) => self
                .dm_messages
                .get(peer_id)
                .and_then(|msgs| msgs.get(idx))
                .map(String::as_str),
            TabContent::GroupChat(group_id) => self
                .group_messages
                .get(group_id)
                .and_then(|msgs| msgs.get(idx))
                .map(String::as_str),
            _ => None,
        }?;
        Some(line.to_string())
    }

    /// Capture the targeted replyable message in `tab` as a reply draft.
    ///
    /// With no explicit cursor this is the newest message with a stable wire
    /// id (the historical behaviour). With a cursor the picked row must itself
    /// carry an id, so a reply can never silently quote a different message.
    /// Attached files render as their canonical chip text in the transcript.
    pub fn begin_reply(
        &mut self,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<p2p_app::ReplyRef> {
        use p2p_app::tui_tabs::TabContent;

        let key = Self::conversation_key(tab)?;
        let (line, id) = match tab {
            TabContent::Chat => {
                let idx = self.replyable_index(&self.message_ids, tab)?;
                (
                    self.messages.get(idx)?.text.as_str(),
                    self.message_ids.get(idx)?.as_deref()?,
                )
            }
            TabContent::Direct(peer_id) => {
                let ids = self.dm_message_ids.get(peer_id)?;
                let idx = self.replyable_index(ids, tab)?;
                (
                    self.dm_messages.get(peer_id)?.get(idx)?.as_str(),
                    ids.get(idx)?.as_deref()?,
                )
            }
            TabContent::GroupChat(group_id) => {
                let ids = self.group_message_ids.get(group_id)?;
                let idx = self.replyable_index(ids, tab)?;
                (
                    self.group_messages.get(group_id)?.get(idx)?.as_str(),
                    ids.get(idx)?.as_deref()?,
                )
            }
            _ => return None,
        };
        let reply = p2p_app::reply::from_display_line(line, id)?;
        self.reply_drafts.insert(key, reply.clone());
        Some(reply)
    }

    /// Index whose wire id is used by reply/reaction/open. An explicit cursor
    /// pins the row; without one we keep scanning backwards for the newest row
    /// with a stable id (meshed group rows can lack one).
    fn replyable_index(
        &self,
        ids: &std::collections::VecDeque<Option<String>>,
        tab: &p2p_app::tui_tabs::TabContent,
    ) -> Option<usize> {
        if self.message_selection_index(tab).is_some() {
            let idx = self.target_index(tab)?;
            return ids
                .get(idx)
                .and_then(|id| id.as_deref())
                .filter(|id| !id.trim().is_empty())
                .map(|_| idx);
        }
        ids.iter()
            .rposition(|id| id.as_deref().is_some_and(|id| !id.trim().is_empty()))
    }

    /// Draft currently attached to `tab`, if any.
    #[must_use]
    pub fn reply_draft(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<&p2p_app::ReplyRef> {
        let key = Self::conversation_key(tab)?;
        self.reply_drafts.get(key.as_str())
    }

    /// Consume the draft for `tab` and return it (used just before sending).
    pub fn take_reply(&mut self, tab: &p2p_app::tui_tabs::TabContent) -> Option<p2p_app::ReplyRef> {
        let key = Self::conversation_key(tab)?;
        self.reply_drafts.remove(key.as_str())
    }

    /// Clear the draft for `tab`; true when one was armed.
    pub fn clear_reply(&mut self, tab: &p2p_app::tui_tabs::TabContent) -> bool {
        let Some(key) = Self::conversation_key(tab) else {
            return false;
        };
        self.reply_drafts.remove(key.as_str()).is_some()
    }

    /// Put a taken draft back (queue failure should not lose it).
    pub fn restore_reply_draft(
        &mut self,
        tab: &p2p_app::tui_tabs::TabContent,
        reply: p2p_app::ReplyRef,
    ) {
        if let Some(key) = Self::conversation_key(tab) {
            self.reply_drafts.insert(key, reply);
        }
    }
}
