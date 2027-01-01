//! `AppState` construction and startup hydration.
//!
//! Extracted from `state.rs`: building an `AppState` from loaded DB data,
//! seeding the broadcast badge, and refreshing blocked peers / viewed watermark.

use super::{AppState, InitialStateData};
use std::collections::HashMap;

impl AppState {
    pub fn new(
        topic_str: String,
        own_nickname: String,
        local_peer_id: String,
        local_nicknames: HashMap<String, String>,
        received_nicknames: HashMap<String, String>,
        self_nicknames_for_peers: HashMap<String, String>,
        data: InitialStateData,
    ) -> Self {
        let mut state = Self::with_initial_fields(
            topic_str,
            own_nickname,
            local_peer_id,
            local_nicknames,
            received_nicknames,
            self_nicknames_for_peers,
            data,
        );
        state.finish_initialization();
        state
    }

    fn with_initial_fields(
        topic_str: String,
        own_nickname: String,
        local_peer_id: String,
        local_nicknames: HashMap<String, String>,
        received_nicknames: HashMap<String, String>,
        self_nicknames_for_peers: HashMap<String, String>,
        data: InitialStateData,
    ) -> Self {
        Self {
            messages: data.messages,
            message_ids: data.message_ids,
            message_db_ids: data.message_db_ids,
            broadcast_receipts: data.broadcast_receipts,
            dm_receipts: data.dm_receipts,
            dm_seen: data.dm_seen,
            peers: data.peers,
            group_summaries: data.groups,
            own_nickname,
            local_peer_id,
            local_nicknames,
            received_nicknames,
            self_nicknames_for_peers,
            topic_str,
            peer_sort_column: 3,
            env: super::INITIAL_TERMINAL_ENV,
            auto_scroll: p2p_app::AutoScrollFlags {
                chat: true,
                log: true,
            },
            palette: p2p_app::theme::Palette::current(),
            ..Self::default()
        }
    }

    /// Load the derived views that depend on the canonical DB after construction.
    pub fn finish_initialization(&mut self) {
        self.reload_blocked_peers();
        self.reload_shares();
        self.rebuild_contacts();
        self.contacts_all.clone_from(&self.contacts);
    }

    /// Seed the broadcast badge from the persisted watermark at startup.
    pub fn seed_broadcast_unread(&mut self, unread: usize) {
        if unread == 0 || self.messages.front().is_none() {
            return;
        }
        self.chat_unread_count = unread;
        self.auto_scroll.chat = false;
        self.chat_scroll_offset = self.messages.len().saturating_sub(unread);
    }

    /// Record that the newest broadcast is on screen.
    pub fn mark_broadcast_viewed(&mut self) {
        self.chat_unread_count = 0;
        if let Err(e) = p2p_app::messages::mark_broadcast_viewed() {
            p2p_app::p2plog_debug(format!("Failed to persist broadcast viewed marker: {e}"));
        }
    }

    /// Current database encryption mode (read from the sidecar config).
    #[must_use]
    pub fn db_encryption_mode(&self) -> String {
        format!(
            "{:?}",
            p2p_app::db_encryption::load_config(&self.db_url).mode
        )
    }

    /// Toggle between identity-derived and plain-text encryption modes,
    /// persisting the choice. Takes effect on next restart.
    pub fn toggle_db_encryption_mode(&self) {
        use p2p_app::db_encryption::{DbEncryptionConfig, DbEncryptionMode, save_config};
        let current = p2p_app::db_encryption::load_config(&self.db_url).mode;
        let next = match current {
            DbEncryptionMode::PlainText => DbEncryptionMode::IdentityDerived,
            _ => DbEncryptionMode::PlainText,
        };
        let config = DbEncryptionConfig {
            mode: next,
            salt: Vec::new(),
        };
        let _ = save_config(&self.db_url, &config);
    }

    /// Refresh the muted-peer set from the `blocked_peers` table (US-054).
    pub fn reload_blocked_peers(&mut self) {
        self.blocked_peers = p2p_app::blocklist::list_blocked_peers()
            .unwrap_or_default()
            .into_iter()
            .collect();
    }
}
