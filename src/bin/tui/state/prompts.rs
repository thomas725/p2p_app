//! Modal prompt lifecycle: opening, cancelling and submitting the shared input.
//!
//! Extracted from `state.rs`: every single-slot editor and picker that borrows
//! the chat composer lives here. The methods only move view state and always
//! go through the canonical `p2p_app` validators; tab precedence stays in
//! `state.rs` (`is_modal_editor`/`has_prompt_or_call_overlay`).

use super::{
    AppState, ContactNicknamePrompt, DeleteMessagePrompt, EditMessagePrompt, FriendRequestPrompt,
    GroupLeavePrompt, ReactionPrompt, TextArea,
};
use ratatui_textarea::CursorMove;

impl AppState {
    /// Open the shared editor for this install's own nickname (Settings tab),
    /// prefilled with the current value and with the cursor at the end.
    pub fn begin_self_nickname_edit(&mut self) {
        self.input_mode = p2p_app::InputMode::EditingNickname;
        self.editing_nickname_peer = None;
        let mut input = TextArea::new(vec![self.own_nickname.clone()]);
        input.move_cursor(CursorMove::End);
        self.chat_input = input;
    }

    /// Open the shared editor for the local display name of `peer_id` (the name
    /// only this install shows). Only an explicit local alias is prefilled —
    /// neither the name we present to that peer nor our own nickname — so an
    /// unchanged submit cannot silently create an alias. Canceling leaves the
    /// stored nickname untouched.
    pub fn begin_local_nickname_edit(&mut self, peer_id: String) {
        let current = self
            .local_nicknames
            .get(&peer_id)
            .cloned()
            .unwrap_or_default();
        self.input_mode = p2p_app::InputMode::EditingLocalNickname;
        self.editing_nickname_peer = Some(peer_id);
        let mut input = TextArea::new(vec![current]);
        input.move_cursor(CursorMove::End);
        self.chat_input = input;
    }

    /// Cancel an in-progress "create/join group" name entry.
    pub fn cancel_group_create(&mut self) {
        if !self.is_creating_group() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
    }

    /// Begin capturing a peer multiaddr to dial (manual peer address entry).
    pub fn begin_dial_peer(&mut self) {
        self.input_mode = p2p_app::InputMode::DialingPeer;
        self.chat_input = TextArea::default();
    }

    /// Cancel an in-progress dial entry.
    pub fn cancel_dial_peer(&mut self) {
        if !self.is_dialing_peer() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
    }

    /// True while the shared input captures a public `PeerId` to look up.
    #[must_use]
    pub const fn is_looking_up_peer(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::LookingUpPeer)
    }

    /// Open the lookup prompt, optionally pre-filled with a failed query.
    pub fn begin_peer_lookup(&mut self, prefill: &str) {
        self.input_mode = p2p_app::InputMode::LookingUpPeer;
        let mut input = TextArea::default();
        input.insert_str(prefill);
        self.chat_input = input;
        self.pending_peer_lookup = None;
    }

    /// Arm a lookup while the query runs. The prompt closes; a failed result
    /// reopens it with the original text via [`Self::begin_peer_lookup`].
    pub fn arm_peer_lookup(&mut self, peer_id: String) {
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
        self.pending_peer_lookup = Some(peer_id);
    }

    /// Cancel a lookup prompt or a query already in flight.
    pub fn cancel_peer_lookup(&mut self) {
        if !self.is_looking_up_peer() && self.pending_peer_lookup.is_none() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
        self.pending_peer_lookup = None;
    }

    /// True while the shared input captures a signed direct-address invite.
    #[must_use]
    pub const fn is_accepting_direct_invite(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::AcceptingDirectInvite)
    }

    /// Open the direct-invite accept prompt, optionally pre-filled.
    pub fn begin_accept_direct_invite(&mut self, prefill: &str) {
        self.input_mode = p2p_app::InputMode::AcceptingDirectInvite;
        let mut input = TextArea::default();
        input.insert_str(prefill);
        self.chat_input = input;
    }

    /// Cancel the direct-invite accept prompt.
    pub fn cancel_accept_direct_invite(&mut self) {
        if !self.is_accepting_direct_invite() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
    }

    /// True while the shared input captures a bootstrap/relay multiaddr.
    #[must_use]
    pub const fn is_adding_network_peer(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::AddingNetworkPeer)
    }

    /// Begin the Settings "add network peer" prompt for `kind`.
    pub fn begin_add_network_peer(&mut self, kind: p2p_app::network_config::NetworkPeerKind) {
        self.input_mode = p2p_app::InputMode::AddingNetworkPeer;
        self.network_peer_kind = Some(kind);
        self.chat_input = TextArea::default();
    }

    /// Cancel an in-progress network-peer entry.
    pub fn cancel_add_network_peer(&mut self) {
        if !self.is_adding_network_peer() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.network_peer_kind = None;
        self.chat_input = TextArea::default();
    }

    /// True while the shared input captures the public-DHT IP allow-list.
    #[must_use]
    pub const fn is_editing_public_dht_addresses(&self) -> bool {
        matches!(
            self.input_mode,
            p2p_app::InputMode::EditingPublicDhtAddresses
        )
    }

    /// Open the Settings IP allow-list prompt, prefilled with the saved list.
    pub fn begin_editing_public_dht_addresses(&mut self) {
        let current = p2p_app::settings::public_dht_addresses().join(", ");
        self.input_mode = p2p_app::InputMode::EditingPublicDhtAddresses;
        self.chat_input = TextArea::new(vec![current]);
    }

    /// Cancel an in-progress public-DHT address edit without writing anything.
    pub fn cancel_public_dht_addresses(&mut self) {
        if !self.is_editing_public_dht_addresses() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.chat_input = TextArea::default();
    }

    /// Reload the persisted network-peer list, clamping the selection.
    ///
    /// Best-effort: a DB error leaves the last known list in place (the node
    /// still starts with the env-var fallbacks).
    pub fn reload_network_peers(&mut self) {
        if let Ok(peers) = p2p_app::network_config::list_network_peers() {
            self.network_peers = peers;
        }
        self.network_peer_selection = self
            .network_peer_selection
            .min(self.network_peers.len().saturating_sub(1));
    }

    /// Move the network-peers highlight with the Settings Up/Down/Home/End keys.
    pub fn move_network_peer_selection(&mut self, key: crossterm::event::KeyCode) {
        let len = self.network_peers.len();
        if len == 0 {
            self.network_peer_selection = 0;
            return;
        }
        let last = len.saturating_sub(1);
        self.network_peer_selection = match key {
            crossterm::event::KeyCode::Up => self.network_peer_selection.saturating_sub(1),
            crossterm::event::KeyCode::Down => {
                self.network_peer_selection.saturating_add(1).min(last)
            }
            crossterm::event::KeyCode::Home | crossterm::event::KeyCode::PageUp => 0,
            crossterm::event::KeyCode::End | crossterm::event::KeyCode::PageDown => last,
            _ => self.network_peer_selection,
        };
    }

    /// Arm a signed friend-request decision prompt, or queue it behind an
    /// active prompt/device-binding prompt. Rust has already verified the
    /// signature and stored the invite; queueing only preserves the UI slot so
    /// no invite is stranded until expiry.
    pub fn enqueue_friend_request(
        &mut self,
        request_id: String,
        peer_id: String,
        display_label: Option<String>,
        notice: String,
    ) {
        if self
            .friend_request_prompt
            .as_ref()
            .is_some_and(|p| p.request_id == request_id)
            || self
                .friend_request_queue
                .iter()
                .any(|p| p.request_id == request_id)
        {
            return;
        }
        let prompt = FriendRequestPrompt {
            request_id,
            device_id: peer_id,
            display_label,
            notice,
        };
        if self.friend_request_prompt.is_none() && self.device_binding_prompt.is_none() {
            self.friend_request_prompt = Some(prompt);
        } else {
            self.friend_request_queue.push_back(prompt);
        }
    }

    /// Promote the next queued friend-request prompt when the slot is free.
    /// Device-binding prompts keep precedence, so a queued invite waits behind
    /// them instead of overwriting the higher-priority decision.
    pub fn promote_friend_request_prompt(&mut self) {
        if self.friend_request_prompt.is_none()
            && self.device_binding_prompt.is_none()
            && let Some(next) = self.friend_request_queue.pop_front()
        {
            self.friend_request_prompt = Some(next);
        }
    }

    /// Total pending friend requests (active prompt + queued).
    #[must_use]
    pub fn pending_friend_request_count(&self) -> usize {
        usize::from(self.friend_request_prompt.is_some())
            .saturating_add(self.friend_request_queue.len())
    }

    /// Remove a resolved friend request from the active slot or queue. The
    /// resolved event carries the canonical request id, so a stale prompt never
    /// outlives the invite it represents.
    pub fn clear_friend_request_prompt(&mut self, request_id: &str) -> bool {
        let active_matches = self
            .friend_request_prompt
            .as_ref()
            .is_some_and(|prompt| prompt.request_id == request_id);
        if active_matches {
            self.friend_request_prompt = None;
            self.promote_friend_request_prompt();
            return true;
        }
        let before = self.friend_request_queue.len();
        self.friend_request_queue
            .retain(|prompt| prompt.request_id != request_id);
        before != self.friend_request_queue.len()
    }

    /// Remember the last `PeerId` that yielded a dial candidate, so an explicit
    /// friend request can be sent without re-entering the ID.
    pub fn set_last_peer_lookup(&mut self, peer_id: String) {
        self.last_peer_lookup = Some(peer_id);
    }

    /// Arm the leave-group confirmation for `group_id` (single slot: an
    /// already-armed prompt is replaced).
    pub fn begin_group_leave(&mut self, group_id: String, display_name: String) {
        self.group_leave_prompt = Some(GroupLeavePrompt {
            group_id,
            display_name,
        });
    }

    /// Clear the leave-group confirmation; true when one was armed.
    pub fn cancel_group_leave(&mut self) -> bool {
        self.group_leave_prompt.take().is_some()
    }

    /// Arm the local-delete confirmation for a sent message in the conversation
    /// shown by `tab_content` (single slot: a previous prompt is replaced).
    pub fn begin_delete_message(
        &mut self,
        message_id: i32,
        is_group: bool,
        preview: String,
        tab_content: p2p_app::tui_tabs::TabContent,
    ) {
        self.delete_message_prompt = Some(DeleteMessagePrompt {
            message_id,
            is_group,
            preview,
            tab_content,
        });
    }

    /// Clear the local-delete confirmation; true when one was armed.
    pub fn cancel_delete_message(&mut self) -> bool {
        self.delete_message_prompt.take().is_some()
    }

    /// True while the shared text input is capturing a reaction emoji (US-008).
    #[must_use]
    pub const fn is_adding_reaction(&self) -> bool {
        self.adding_reaction.is_some()
    }

    /// True while the shared text input is replacing a sent message's body.
    #[must_use]
    pub const fn is_editing_message(&self) -> bool {
        self.editing_message.is_some()
    }

    /// Open the shared editor pre-filled with a sent message's full body.
    pub fn begin_edit_message(
        &mut self,
        message_id: i32,
        is_group: bool,
        original: String,
        tab_content: p2p_app::tui_tabs::TabContent,
    ) {
        self.input_mode = p2p_app::InputMode::EditingMessage;
        self.editing_message = Some(EditMessagePrompt {
            message_id,
            is_group,
            tab_content,
        });
        self.chat_input = TextArea::new(vec![original]);
    }

    /// Cancel an in-progress local edit, leaving the stored body untouched.
    pub fn cancel_edit_message(&mut self) -> bool {
        let was_editing = self.editing_message.take().is_some();
        if was_editing {
            self.input_mode = p2p_app::InputMode::Chat;
            self.chat_input = TextArea::default();
        }
        was_editing
    }

    /// Open the shared editor for a reaction on the targeted message in `tab`.
    /// Returns `false` when the conversation has no stable wire id to react to.
    pub fn begin_reaction(&mut self, tab: &p2p_app::tui_tabs::TabContent) -> bool {
        let Some(msg_id) = self.target_message_id(tab) else {
            return false;
        };
        self.input_mode = p2p_app::InputMode::AddingReaction;
        self.adding_reaction = Some(ReactionPrompt { msg_id });
        self.chat_input = TextArea::default();
        true
    }

    /// Cancel an in-progress reaction, leaving the stored reactions untouched.
    pub fn cancel_reaction(&mut self) -> bool {
        let was_adding = self.adding_reaction.take().is_some();
        if was_adding {
            self.input_mode = p2p_app::InputMode::Chat;
            self.chat_input = TextArea::default();
        }
        was_adding
    }

    /// True while a modal prompt owns the shared input. See
    /// [`p2p_app::InputMode::is_modal_editor`] for why Contacts search is not
    /// included.
    #[must_use]
    pub const fn is_modal_editor(&self) -> bool {
        self.input_mode.is_modal_editor()
    }

    /// True while a confirmation prompt or a live call covers the screen.
    ///
    /// These surfaces render above the ordinary popup and own both keyboard and
    /// mouse. `AppState::popup` and modal editors are deliberately excluded:
    /// a click still dismisses the visible popup, while an editor with no popup
    /// swallows navigation without being a full-screen confirmation.
    #[must_use]
    pub fn has_prompt_or_call_overlay(&self) -> bool {
        self.device_binding_prompt.is_some()
            || self.friend_request_prompt.is_some()
            || self.group_leave_prompt.is_some()
            || self.delete_message_prompt.is_some()
            || self.share_delete_prompt.is_some()
            || self.share_symlink_override_prompt.is_some()
            || self
                .call_session
                .as_ref()
                .is_some_and(p2p_app::CallSession::is_active)
    }

    /// True while the shared text input is capturing a nickname edit (either
    /// this install's own nickname, a per-peer announced nickname, or a peer's
    /// local display name).
    pub const fn is_editing_nickname(&self) -> bool {
        matches!(
            self.input_mode,
            p2p_app::InputMode::EditingNickname | p2p_app::InputMode::EditingLocalNickname
        )
    }

    /// True while the editor is setting the local display name of
    /// [`Self::editing_nickname_peer`].
    pub const fn is_editing_local_nickname(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::EditingLocalNickname)
    }

    /// True while the shared input captures a user contact's owner-side name.
    #[must_use]
    pub const fn is_editing_contact_nickname(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::EditingContactNickname)
    }

    /// Open the contact-nickname editor for one bound user contact. The target
    /// is captured here so a selection change cannot retarget the write.
    pub fn begin_contact_nickname_edit(&mut self, prompt: ContactNicknamePrompt) {
        self.input_mode = p2p_app::InputMode::EditingContactNickname;
        self.contact_nickname_prompt = Some(prompt);
        self.chat_input = TextArea::default();
    }

    /// Close the contact-nickname editor without writing anything.
    pub fn cancel_contact_nickname_edit(&mut self) {
        if !self.is_editing_contact_nickname() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.contact_nickname_prompt = None;
        self.chat_input = TextArea::default();
    }

    /// True while the shared text input is capturing a group name.
    pub const fn is_creating_group(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::CreatingGroup)
    }
    #[must_use]
    pub const fn is_dialing_peer(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::DialingPeer)
    }

    /// True while the shared input captures a device location-track filter.
    #[must_use]
    pub const fn is_exporting_location_track(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::ExportingLocationTrack)
    }

    /// Open the one-line `from;to` export prompt for a single DM device.
    pub fn begin_export_location_track(&mut self, peer_id: String) {
        self.input_mode = p2p_app::InputMode::ExportingLocationTrack;
        self.location_export_peer_id = Some(peer_id);
        self.chat_input = TextArea::default();
    }

    /// Close the export prompt without writing anything.
    pub fn cancel_export_location_track(&mut self) {
        if !self.is_exporting_location_track() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.location_export_peer_id = None;
        self.chat_input = TextArea::default();
    }

    pub fn cancel_nickname_edit(&mut self) {
        if !self.is_editing_nickname() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        self.editing_nickname_peer = None;
        self.chat_input = TextArea::default();
    }
}
