//! Shares-tab view state and prompt transitions.
//!
//! Extracted from `state.rs`: the Shares suffix tab owns a lot of cursor,
//! grant, manifest-draft, discovery and prompt state of its own. Every policy
//! decision still lives in `p2p_app::shares`; these methods only move the
//! TUI's view state and share the canonical store's snapshots.

use super::super::TextArea;
use super::{
    AppState, ShareDeletePrompt, ShareGrantAction, ShareGrantPrompt, SharePromptTarget,
    ShareSymlinkOverridePrompt,
};
use ratatui_textarea::CursorMove;

impl AppState {
    /// Highlight a share and reset share-scoped cursors when the share changes.
    /// A grant or manifest index is only meaningful for the share it came from,
    /// so carrying it across rows could revoke the wrong user or publish paths
    /// from another share after a wheel/click.
    pub fn select_share(&mut self, index: usize) {
        let index = index.min(self.shares.len().saturating_sub(1));
        if index != self.share_selection {
            self.share_grant_selection = 0;
            self.reset_share_manifest_draft();
        }
        self.share_selection = index;
        // Selecting a share (including re-selecting it after a reload) must
        // leave the deletion token matching the manifest now on screen.
        self.sync_share_manifest_draft();
    }

    /// Forget the in-progress manifest deletion draft.
    pub fn reset_share_manifest_draft(&mut self) {
        self.share_manifest_selection = 0;
        self.share_deleted_paths.clear();
        self.share_manifest_revision = None;
    }

    /// Revalidate the manifest draft against the selected share. A changed
    /// revision or a path that no longer exists discards the whole draft, since
    /// it was built against a snapshot the owner no longer considers current.
    pub fn sync_share_manifest_draft(&mut self) {
        let (revision, last, paths_still_exist) = {
            let Some(share) = self.shares.get(self.share_selection) else {
                self.reset_share_manifest_draft();
                return;
            };
            if !p2p_app::shares::manifest_matches_share(share) {
                self.reset_share_manifest_draft();
                return;
            }
            let Some(manifest) = share.manifest.as_ref() else {
                self.reset_share_manifest_draft();
                return;
            };
            let paths_still_exist = self
                .share_deleted_paths
                .iter()
                .all(|path| manifest.entries.iter().any(|entry| entry.path == *path));
            (
                manifest.revision,
                manifest.entries.len().saturating_sub(1),
                paths_still_exist,
            )
        };
        if self.share_manifest_revision != Some(revision) || !paths_still_exist {
            self.reset_share_manifest_draft();
        }
        self.share_manifest_revision = Some(revision);
        self.share_manifest_selection = self.share_manifest_selection.min(last);
    }

    /// Cached manifest for the highlighted share when its revision matches the
    /// canonical share row. Stale snapshots are not valid write bases.
    #[must_use]
    pub fn selected_share_manifest(&self) -> Option<&p2p_app::shares::ShareManifest> {
        let share = self.shares.get(self.share_selection)?;
        if !p2p_app::shares::manifest_matches_share(share) {
            return None;
        }
        share.manifest.as_ref()
    }

    /// Move the highlighted manifest file with `Ctrl+Left`/`Ctrl+Right`.
    pub fn move_share_manifest_selection(&mut self, delta: isize) {
        self.sync_share_manifest_draft();
        let Some(manifest) = self.selected_share_manifest() else {
            return;
        };
        let last = manifest.entries.len().saturating_sub(1);
        let current = self.share_manifest_selection.min(last);
        self.share_manifest_selection = if delta < 0 {
            current.saturating_sub(1)
        } else {
            current.saturating_add(1).min(last)
        };
    }

    /// Mark or unmark the highlighted manifest file for deletion.
    pub fn toggle_share_manifest_deletion(&mut self) {
        self.sync_share_manifest_draft();
        let Some(path) = self
            .selected_share_manifest()
            .and_then(|manifest| manifest.entries.get(self.share_manifest_selection))
            .map(|entry| entry.path.clone())
        else {
            return;
        };
        if !self.share_deleted_paths.remove(&path) {
            let _ = self.share_deleted_paths.insert(path);
        }
    }

    /// Connected peers in the canonical order used by the Shares network pane.
    #[must_use]
    pub fn share_device_ids(&self) -> Vec<String> {
        self.connected.sorted_connected_device_ids()
    }

    /// Peer the Shares network actions target, if any peer is connected.
    #[must_use]
    pub fn selected_share_device_id(&self) -> Option<String> {
        self.share_device_ids()
            .get(self.share_device_selection)
            .cloned()
    }

    /// Keep the network-peer cursor inside the current connected-peer list.
    ///
    /// When `preferred` is still connected, keep it selected so connect/disconnect
    /// churn does not retarget share actions to a different peer.
    pub fn clamp_share_device_selection(&mut self, preferred: Option<&str>) {
        let ids = self.share_device_ids();
        if ids.is_empty() {
            self.share_device_selection = 0;
            return;
        }
        if let Some(selected) = p2p_app::connected::select_preferred_peer(&ids, preferred)
            && let Some(idx) = ids.iter().position(|id| id == selected)
        {
            self.share_device_selection = idx;
            return;
        }
        self.share_device_selection = self.share_device_selection.min(ids.len().saturating_sub(1));
    }

    /// Move the Shares network-peer cursor with Left/Right.
    pub fn move_share_device_selection(&mut self, key: crossterm::event::KeyCode) {
        use crossterm::event::KeyCode;
        let last = self.share_device_ids().len().saturating_sub(1);
        self.share_device_selection = match key {
            KeyCode::Left => self.share_device_selection.saturating_sub(1),
            KeyCode::Right => self.share_device_selection.saturating_add(1).min(last),
            _ => self.share_device_selection,
        };
    }

    /// Merge a `share_offered` event into the discovery pane. The highlighted
    /// row follows its `(peer, share)` key across a retransmit so a new offer
    /// cannot silently retarget `Enter`.
    pub fn record_discovered_share(&mut self, peer_id: String, offer: p2p_app::shares::ShareOffer) {
        let selected_key = self
            .discovered_shares
            .get(self.share_discovery_selection)
            .map(p2p_app::shares::DiscoveredShare::key);
        p2p_app::shares::merge_discovered_share(&mut self.discovered_shares, peer_id, offer);
        self.clamp_share_discovery_selection();
        self.restore_discovered_selection(selected_key);
    }

    /// Drop a discovered row after it has been accepted, following the same
    /// key as the offer list so only that peer's announcement disappears.
    pub fn remove_discovered_share(&mut self, peer_id: &str, share_id: &str) {
        let selected_key = self
            .discovered_shares
            .get(self.share_discovery_selection)
            .map(p2p_app::shares::DiscoveredShare::key);
        self.discovered_shares
            .retain(|row| row.peer_id != peer_id || row.offer.share_id != share_id);
        self.clamp_share_discovery_selection();
        self.restore_discovered_selection(selected_key);
    }

    /// Highlighted discovered offer, if any.
    #[must_use]
    pub fn selected_discovered_share(&self) -> Option<&p2p_app::shares::DiscoveredShare> {
        self.discovered_shares.get(self.share_discovery_selection)
    }

    /// Keep the discovery cursor inside the current offer list.
    pub fn clamp_share_discovery_selection(&mut self) {
        let last = self.discovered_shares.len().saturating_sub(1);
        self.share_discovery_selection = self.share_discovery_selection.min(last);
    }

    /// Move the discovered-offer cursor with `j`/`k` without changing any
    /// other Shares tab selection.
    pub fn move_share_discovery_selection(&mut self, delta: isize) {
        self.clamp_share_discovery_selection();
        if self.discovered_shares.is_empty() {
            return;
        }
        let last = self.discovered_shares.len().saturating_sub(1);
        self.share_discovery_selection = if delta < 0 {
            self.share_discovery_selection.saturating_sub(1)
        } else {
            self.share_discovery_selection.saturating_add(1).min(last)
        };
    }

    /// Follow a previously selected offer across a merge or removal.
    fn restore_discovered_selection(&mut self, selected_key: Option<(String, String)>) {
        let Some(key) = selected_key else {
            return;
        };
        let Some(index) = self
            .discovered_shares
            .iter()
            .position(|row| row.key() == key)
        else {
            return;
        };
        self.share_discovery_selection = index;
    }

    /// Clamp the grant cursor after a store reload changes the selected share's
    /// grants (for example, after the highlighted grant is revoked).
    fn clamp_share_grant_selection(&mut self) {
        let grant_count = self
            .shares
            .get(self.share_selection)
            .and_then(|share| self.share_grants.get(&share.share_id))
            .map_or(0, Vec::len);
        self.share_grant_selection = self
            .share_grant_selection
            .min(grant_count.saturating_sub(1));
    }

    /// Re-read the shares table. A DB failure keeps the last good snapshot and
    /// is logged, so a broken DB never blanks the tab (fail-open, like the
    /// other best-effort UI reloads).
    pub fn reload_shares(&mut self) {
        // A reload replaces every manifest snapshot and share revision, so no
        // deletion mark or cursor from the old view can survive it.
        self.reset_share_manifest_draft();
        match p2p_app::shares::list_shares() {
            Ok(shares) => self.shares = shares,
            Err(error) => p2p_app::p2plog_debug(format!("Failed to reload shares: {error}")),
        }
        match p2p_app::shares::list_all_grants() {
            Ok(grants) => self.share_grants = grants,
            Err(error) => p2p_app::p2plog_debug(format!("Failed to reload share grants: {error}")),
        }
        self.select_share(self.share_selection);
        self.clamp_share_grant_selection();
    }

    /// Arm the local share-delete confirmation (single slot: a previous prompt
    /// is replaced). The displayed name is captured for the confirmation text.
    pub fn begin_share_delete(&mut self, share_id: String, name: String) {
        self.share_delete_prompt = Some(ShareDeletePrompt { share_id, name });
    }

    /// Clear the local share-delete confirmation; true when one was armed.
    pub fn cancel_share_delete(&mut self) -> bool {
        self.share_delete_prompt.take().is_some()
    }

    /// Arm the symlink override confirmation for the active add-files prompt.
    pub fn begin_share_symlink_override(&mut self, share_id: String, source: String) {
        self.share_symlink_override_prompt = Some(ShareSymlinkOverridePrompt { share_id, source });
    }

    /// Clear the symlink override confirmation; true when one was armed.
    pub fn cancel_share_symlink_override(&mut self) -> bool {
        self.share_symlink_override_prompt.take().is_some()
    }

    /// True while the shared input captures a private-share grant user id.
    #[must_use]
    pub const fn is_editing_share_grant(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::EditingShareGrant)
    }

    /// True while the grant editor is a revoke confirmation. Its prefilled id
    /// is display-only: the stored action owns the target of the DB write.
    #[must_use]
    pub const fn is_revoking_share_grant(&self) -> bool {
        match self.share_grant_prompt.as_ref() {
            Some(prompt) => matches!(prompt.action, ShareGrantAction::Revoke { .. }),
            None => false,
        }
    }

    /// Grants on the currently highlighted share, empty when none is selected.
    #[must_use]
    pub fn selected_share_grants(&self) -> &[p2p_app::shares::ShareGrant] {
        self.shares
            .get(self.share_selection)
            .and_then(|share| self.share_grants.get(&share.share_id))
            .map_or(&[], Vec::as_slice)
    }

    /// Open the shared editor to add a grant on `share_id`, defaulting to the
    /// same `readonly` mode Flutter's add dialog starts with.
    pub fn begin_add_share_grant(&mut self, share_id: String) {
        self.input_mode = p2p_app::InputMode::EditingShareGrant;
        self.share_grant_prompt = Some(ShareGrantPrompt {
            share_id,
            action: ShareGrantAction::Add {
                mode: p2p_app::shares::ShareMode::ReadOnly,
            },
        });
        self.chat_input = TextArea::default();
    }

    /// Open the shared editor to revoke `user_id` from `share_id`. The id is
    /// pre-filled as a read-only confirmation; `Enter` commits the stored
    /// target and `Esc` cancels without changing the grant.
    pub fn begin_revoke_share_grant(&mut self, share_id: String, user_id: String) {
        self.input_mode = p2p_app::InputMode::EditingShareGrant;
        self.share_grant_prompt = Some(ShareGrantPrompt {
            share_id,
            action: ShareGrantAction::Revoke {
                user_id: user_id.clone(),
            },
        });
        self.chat_input = TextArea::new(vec![user_id]);
    }

    /// Switch the add prompt between the two canonical grant modes. Revoke
    /// prompts have no mode and are left untouched.
    pub const fn toggle_share_grant_mode(&mut self) {
        let Some(prompt) = self.share_grant_prompt.as_mut() else {
            return;
        };
        if let ShareGrantAction::Add { mode } = &mut prompt.action {
            *mode = match *mode {
                p2p_app::shares::ShareMode::ReadOnly => p2p_app::shares::ShareMode::ReadWrite,
                p2p_app::shares::ShareMode::ReadWrite => p2p_app::shares::ShareMode::ReadOnly,
            };
        }
    }

    /// Cancel an in-progress grant edit, leaving the persisted grants untouched.
    pub fn cancel_share_grant(&mut self) -> bool {
        let was_editing = self.share_grant_prompt.take().is_some();
        if was_editing {
            self.input_mode = p2p_app::InputMode::Chat;
            self.chat_input = TextArea::default();
        }
        was_editing
    }

    /// True while the shared input captures a new share display name.
    #[must_use]
    pub const fn is_creating_share(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::CreatingShare)
    }

    /// Open the shared editor for a new private, read-only share. No local root
    /// is captured here: binding a real folder stays a native-only action.
    pub fn begin_create_share(&mut self) {
        self.input_mode = p2p_app::InputMode::CreatingShare;
        self.chat_input = TextArea::default();
    }

    /// Close the share-name prompt without writing anything.
    pub fn cancel_create_share(&mut self) -> bool {
        let was_editing = self.is_creating_share();
        if was_editing {
            self.input_mode = p2p_app::InputMode::Chat;
            self.chat_input = TextArea::default();
        }
        was_editing
    }

    /// True while the shared input captures a share's local folder.
    #[must_use]
    pub const fn is_binding_share(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::BindingShare)
    }

    /// Open the folder-binding editor for one share. The target is stored so a
    /// cursor move or reload cannot redirect the write; the current root is
    /// prefilled, and an empty submission clears the binding.
    pub fn begin_bind_share(&mut self, share_id: String, current_root: Option<&str>) {
        self.input_mode = p2p_app::InputMode::BindingShare;
        self.share_prompt_target = Some(SharePromptTarget {
            share_id,
            entry_path: None,
        });
        let mut input = TextArea::new(vec![current_root.unwrap_or_default().to_string()]);
        input.move_cursor(CursorMove::End);
        self.chat_input = input;
    }

    /// Close the folder-binding prompt without touching the canonical store.
    pub fn cancel_share_binding(&mut self) -> bool {
        let was_binding = self.is_binding_share();
        if was_binding {
            self.input_mode = p2p_app::InputMode::Chat;
            self.share_prompt_target = None;
            self.chat_input = TextArea::default();
        }
        was_binding
    }

    /// True while the shared input captures explicit local files for a share.
    #[must_use]
    pub const fn is_adding_share_files(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::AddingShareFiles)
    }

    /// Open the explicit-file editor for one share. The target is stored in the
    /// same slot as folder binding so a cursor move or reload cannot redirect
    /// the manifest write.
    pub fn begin_add_share_files(&mut self, share_id: String) {
        self.input_mode = p2p_app::InputMode::AddingShareFiles;
        self.share_prompt_target = Some(SharePromptTarget {
            share_id,
            entry_path: None,
        });
        self.share_symlink_override_prompt = None;
        self.chat_input = TextArea::default();
    }

    /// Close the explicit-file prompt without touching the canonical store.
    pub fn cancel_add_share_files(&mut self) -> bool {
        let was_adding = self.is_adding_share_files();
        if was_adding {
            self.input_mode = p2p_app::InputMode::Chat;
            self.share_prompt_target = None;
            self.chat_input = TextArea::default();
        }
        self.cancel_share_symlink_override();
        was_adding
    }

    /// True while the shared input captures a new path for one manifest entry.
    #[must_use]
    pub const fn is_renaming_share_entry(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::RenamingShareEntry)
    }

    /// Open the rename editor for one manifest entry. The share id and old path
    /// are captured now so a cursor move or reload cannot retarget the write;
    /// the old path is prefilled for editing.
    pub fn begin_share_rename(&mut self, share_id: String, old_path: String) {
        self.input_mode = p2p_app::InputMode::RenamingShareEntry;
        let mut input = TextArea::new(vec![old_path.clone()]);
        input.move_cursor(CursorMove::End);
        self.chat_input = input;
        self.share_prompt_target = Some(SharePromptTarget {
            share_id,
            entry_path: Some(old_path),
        });
    }

    /// Close the rename prompt without touching the canonical store.
    pub fn cancel_share_rename(&mut self) -> bool {
        let was_renaming = self.is_renaming_share_entry();
        if was_renaming {
            self.input_mode = p2p_app::InputMode::Chat;
            self.share_prompt_target = None;
            self.chat_input = TextArea::default();
        }
        was_renaming
    }

    /// Move the highlighted grant in the selected share's detail pane. Bare
    /// arrows keep owning the share list; the modifier targets the grant.
    pub fn move_share_grant_selection(&mut self, delta: isize) {
        let last = self.selected_share_grants().len().saturating_sub(1);
        let current = self.share_grant_selection.min(last);
        self.share_grant_selection = if delta < 0 {
            current.saturating_sub(1)
        } else {
            current.saturating_add(1).min(last)
        };
    }
}
