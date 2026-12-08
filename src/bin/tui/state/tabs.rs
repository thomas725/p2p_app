//! Tab transitions and Direct-tab scroll state.
//!
//! Extracted from `state.rs`: every keyboard/mouse tab transition goes through
//! `switch_to_tab` (which finalizes inline input first), and Direct tabs get
//! both scroll panes seeded on open so input works before the first frame.

use super::AppState;
use p2p_app::tui_tabs::TabContent;

impl AppState {
    /// Keep the applied query and clear the shared box instead of letting its
    /// text follow the user to the destination tab.
    pub fn finalize_tab_input(&mut self) {
        self.cancel_nickname_edit();
        self.cancel_contact_nickname_edit();
        self.cancel_share_grant();
        self.cancel_share_binding();
        self.cancel_add_share_files();
        self.cancel_share_rename();
        self.cancel_create_share();
        self.cancel_export_location_track();
        self.cancel_public_dht_addresses();
        self.cancel_accept_direct_invite();
        self.end_contact_search(true);
    }

    /// Move focus to `tab_index`, finalizing inline input first.
    pub fn switch_to_tab(&mut self, tab_index: usize) {
        self.finalize_tab_input();
        self.active_tab = tab_index;
    }

    /// Ensure both panes of a Direct tab have scroll state in `AppState`.
    pub fn ensure_dm_scroll_state(&mut self, peer_id: &str) {
        self.dm_scroll_state
            .entry(peer_id.to_string())
            .or_insert((0, true));
        self.dm_broadcast_scroll_state
            .entry(peer_id.to_string())
            .or_insert((0, true));
    }

    /// Open (or focus) a Direct tab with both scroll panes ready for input.
    pub fn open_dm_tab(&mut self, peer_id: &str) -> usize {
        self.ensure_dm_scroll_state(peer_id);
        self.dynamic_tabs.add_dm_tab(peer_id.to_string())
    }

    /// Close a dynamic tab through one path for keyboard and pointer input.
    pub fn close_dynamic_tab(&mut self, tab_content: &TabContent) -> bool {
        let Some(closed_idx) = self.dynamic_tabs.remove_tab(tab_content) else {
            return false;
        };
        if let TabContent::Direct(peer_id) = tab_content {
            self.clear_typing(peer_id);
        }
        if let Some(key) = Self::conversation_key(tab_content) {
            self.reply_drafts.remove(&key);
            self.message_selection.remove(&key);
        }
        let next_tab = super::focus_after_close(self.active_tab, closed_idx);
        self.switch_to_tab(next_tab);
        self.peer_selection = 0;
        p2p_app::p2plog_debug(format!("Closed tab: {tab_content:?}"));
        true
    }
}
