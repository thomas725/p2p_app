//! Group-list and identity refresh bookkeeping.
//!
//! Extracted from `state.rs`: keeping the in-memory group summaries, the
//! local side of leaving a group, and this install's own user identity in
//! sync with the database. Policy stays in `crate::groups`/`crate::identity`.

use super::AppState;
use std::cmp::Ordering;

impl AppState {
    /// Apply the local side of leaving `group_id` after the DB rows are gone.
    pub fn apply_group_leave(&mut self, group_id: &str) {
        self.reload_group_summaries();
        self.group_selection = self
            .group_selection
            .min(self.group_summaries.len().saturating_sub(1));
        self.group_messages.remove(group_id);
        self.group_message_ids.remove(group_id);
        self.group_message_db_ids.remove(group_id);
        self.group_message_peer_ids.remove(group_id);
        self.group_scroll_state.remove(group_id);
        self.group_unread_count.remove(group_id);
        self.reply_drafts.remove(&format!("group:{group_id}"));
        self.message_selection.remove(&format!("group:{group_id}"));
        if let Some(closed) = self.dynamic_tabs.remove_group_tab(group_id) {
            let next_tab = match closed.cmp(&self.active_tab) {
                Ordering::Equal => p2p_app::tui_tabs::FIXED_TAB_COUNT.saturating_sub(1),
                Ordering::Less => self.active_tab.saturating_sub(1),
                Ordering::Greater => self.active_tab,
            };
            self.switch_to_tab(next_tab);
        }
    }

    /// Refresh the group list from the database.
    pub fn reload_group_summaries(&mut self) {
        if let Ok(summaries) = p2p_app::groups::list_groups_with_member_counts() {
            self.group_summaries = summaries;
        }
    }

    /// Re-resolve this install's user identity for the Settings tab.
    pub fn refresh_my_user(&mut self) {
        self.own_user_id = p2p_app::identity::my_user_id().ok().flatten();
        self.own_user_devices = match p2p_app::identity::my_user_devices() {
            Ok(devices) => devices
                .into_iter()
                .map(|(peer_id, bound_at)| (peer_id, p2p_app::format_peer_datetime(bound_at)))
                .collect(),
            Err(e) => {
                p2p_app::p2plog_debug(format!("Failed to refresh own user identity: {e}"));
                Vec::new()
            }
        };
    }
}
