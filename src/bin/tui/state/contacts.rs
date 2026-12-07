//! Contacts-tab roster: stats, grouping, sorting, filtering and selection.
//!
//! Extracted from `state.rs`: everything that derives the visible Contacts
//! table lives here. Grouping and ordering stay in the shared `p2p_app`
//! helpers; these methods only feed them the live in-memory peer state and
//! keep the cursor on the same contact across re-sorts.

use super::{AppState, ContactNicknamePrompt, TextArea};
use p2p_app::contacts::ContactDeviceInput;
use p2p_app::messages::PeerMessageStats;
use std::collections::{HashMap, HashSet, VecDeque};

/// Whether a contact row matches the (lowercased) search query.
///
/// A grouped user stays findable by any of its devices' peer ids or display
/// names, so the filter never hides a machine the user is looking for.
#[must_use]
pub fn contact_matches(contact: &p2p_app::contacts::ContactRow, query_lower: &str) -> bool {
    contact.contact_id.to_lowercase().contains(query_lower)
        || contact.display_name.to_lowercase().contains(query_lower)
        || contact.device_rows.iter().any(|d| {
            d.peer_id.to_lowercase().contains(query_lower)
                || d.display_name.to_lowercase().contains(query_lower)
        })
}

impl AppState {
    /// Re-sort the Contacts tab: refresh the per-contact stats, rebuild the
    /// contact rows from the live peer list, and order them by the active
    /// column/order while keeping the selected contact (by id) selected. A
    /// device-row selection collapses onto its contact row here.
    pub fn resort_peers(&mut self) {
        // Capture the selection BEFORE rebuilding/re-sorting. Rebuilding changes
        // row order, so reading the id afterwards (the old index into the new
        // list) would select whichever contact now occupies that position.
        let selected_contact_id = self.selected_contact_id();
        self.broadcast_sent_to_peer =
            p2p_app::messages::get_all_peer_stats().map_or_default(|stats| {
                stats
                    .into_iter()
                    .map(|(pid, s)| (pid, usize::try_from(s.broadcast_sent_to_peer).unwrap_or(0)))
                    .collect()
            });
        self.rebuild_contacts();
        self.contacts = p2p_app::contacts::sort_canonical_rows(
            &self.contacts,
            self.peer_sort_column,
            self.peer_sort_ascending,
        );
        self.contacts_all.clone_from(&self.contacts);
        self.apply_contact_search_with(selected_contact_id);
    }

    /// Re-derive [`Self::contacts`] from the unfiltered [`Self::contacts_all`]
    /// with the active search query, keeping the currently selected contact
    /// selected when it survives the filter (otherwise the selection falls back
    /// to the first row).
    pub fn apply_contact_search(&mut self) {
        let previous = self.selected_contact_id();
        self.apply_contact_search_with(previous);
    }

    /// Shared filter+restore step for [`Self::apply_contact_search`] and
    /// [`Self::resort_peers`]. `previous` is the contact id selected before the
    /// list changed; callers that re-sort must capture it before rebuilding.
    fn apply_contact_search_with(&mut self, previous: Option<String>) {
        if self.contact_search.is_empty() {
            self.contacts.clone_from(&self.contacts_all);
        } else {
            let query = self.contact_search.to_lowercase();
            self.contacts = self
                .contacts_all
                .iter()
                .filter(|c| contact_matches(c, &query))
                .cloned()
                .collect();
        }
        self.peer_selection = previous
            .and_then(|contact_id| {
                self.contacts
                    .iter()
                    .position(|c| c.contact_id == contact_id)
            })
            .unwrap_or(0)
            .min(self.contacts.len().saturating_sub(1));
    }

    /// Set the Contacts-tab search query and re-filter the table.
    pub fn set_contact_search(&mut self, query: &str) {
        self.contact_search = query.to_string();
        self.apply_contact_search();
    }

    /// True while the shared text input is capturing a Contacts search query.
    pub const fn is_searching_contacts(&self) -> bool {
        matches!(self.input_mode, p2p_app::InputMode::SearchingContacts)
    }

    /// Open the Contacts search box, pre-filled with the active query so it can
    /// be edited (clearing it and confirming restores the full list).
    pub fn begin_contact_search(&mut self) {
        self.input_mode = p2p_app::InputMode::SearchingContacts;
        let mut input = TextArea::default();
        input.insert_str(&self.contact_search);
        self.chat_input = input;
    }

    /// Leave the search box; `keep_query` keeps the filter applied (Enter) or
    /// clears it and restores the full list (Esc).
    pub fn end_contact_search(&mut self, keep_query: bool) {
        if !self.is_searching_contacts() {
            return;
        }
        self.input_mode = p2p_app::InputMode::Chat;
        if !keep_query {
            self.set_contact_search("");
        }
        self.chat_input = TextArea::default();
    }

    /// The selected row of the flattened Contacts table, in the contact list's
    /// display order (contact rows plus any expanded device rows).
    pub fn selected_contact_ref(&self) -> Option<p2p_app::tui_helpers::ContactTableRowRef> {
        let plan =
            p2p_app::tui_helpers::contact_table_plan(&self.contacts, &self.expanded_contact_ids);
        plan.get(self.peer_selection).copied()
    }

    /// Peer whose info a Peer Info shortcut should show on `tab`.
    ///
    /// Contacts uses the selected device, Direct its partner, Chat/GroupChat
    /// the newest row with a known sender (our own rows have none), Settings
    /// the first connected peer (else first bound device), and every other tab
    /// has no target. Keeping the rule here means the keyboard binding and the
    /// mouse-click handler agree on what "the sender" is.
    #[must_use]
    pub fn peer_info_target(&self, tab: &p2p_app::tui_tabs::TabContent) -> Option<String> {
        use p2p_app::tui_tabs::TabContent;

        match tab {
            TabContent::Contacts => self.selected_contact_peer_id(),
            TabContent::Direct(peer_id) => Some(peer_id.clone()),
            TabContent::Chat => self
                .messages
                .iter()
                .rev()
                .find_map(|message| message.sender_peer_id.clone()),
            TabContent::GroupChat(group_id) => self
                .group_message_peer_ids
                .get(group_id)
                .and_then(|ids| ids.iter().rev().find_map(Clone::clone)),
            TabContent::Settings => {
                let connected: HashSet<String> = self
                    .connected
                    .connected_peer_ids()
                    .map(str::to_owned)
                    .collect();
                p2p_app::tui_render::settings_peer_target(&connected, &self.own_user_devices)
            }
            _ => None,
        }
    }

    /// The peer ID the current selection targets: the contact's best device, or
    /// the exact device of a selected device row.
    pub fn selected_contact_peer_id(&self) -> Option<String> {
        self.selected_contact_ref()
            .and_then(|row| row.peer_id(&self.contacts).map(str::to_owned))
    }

    /// The contact ID owning the current selection (used to preserve the
    /// selection across re-sorts).
    pub fn selected_contact_id(&self) -> Option<String> {
        self.selected_contact_ref()
            .and_then(|row| row.contact_id(&self.contacts).map(str::to_owned))
    }

    /// Target for the owner-side contact-nickname editor.
    ///
    /// Only another user's contact row qualifies: unbound devices keep their
    /// device-level `peer_local_nickname` editor on Peer Info, a device row
    /// inside a user contact must not silently retarget the aggregate write,
    /// and this install's own user cannot be nicknamed as a contact (the
    /// canonical writer refuses it).
    pub fn selected_contact_nickname_target(&self) -> Option<ContactNicknamePrompt> {
        let p2p_app::tui_helpers::ContactTableRowRef::Contact(idx) = self.selected_contact_ref()?
        else {
            return None;
        };
        let contact = self.contacts.get(idx)?;
        if !contact.is_user || self.own_user_id.as_deref() == Some(contact.contact_id.as_str()) {
            return None;
        }
        Some(ContactNicknamePrompt {
            contact_user_id: contact.contact_id.clone(),
            display_name: contact.display_name.clone(),
        })
    }

    /// Expand/collapse the selected contact's device rows. No-op on a
    /// single-device contact or a device row.
    pub fn toggle_expand_selected_contact(&mut self) {
        let Some(p2p_app::tui_helpers::ContactTableRowRef::Contact(idx)) =
            self.selected_contact_ref()
        else {
            return;
        };
        let Some(contact) = self.contacts.get(idx) else {
            return;
        };
        if contact.device_count <= 1 {
            return;
        }
        let contact_id = contact.contact_id.clone();
        if self.expanded_contact_ids.contains(&contact_id) {
            self.expanded_contact_ids.remove(&contact_id);
        } else {
            self.expanded_contact_ids.insert(contact_id);
        }
    }

    /// Rebuild `self.contacts` from the live peer list through the shared
    /// grouping builder (`contacts::build_contact_rows`).
    ///
    /// The grouping/aggregation is the same pure logic the DB loader and the
    /// Flutter binding use; only the device inputs (and the display-name
    /// resolution) come from the live in-memory state, so the Contacts tab
    /// never regresses peers that haven't been persisted yet. Identity lookups
    /// are defensive: when they fail (or the DB is unreachable) every device
    /// stays an unbound single-device row — exactly the pre-contacts rendering.
    pub(super) fn rebuild_contacts(&mut self) {
        let stats: HashMap<String, PeerMessageStats> = self
            .peers
            .iter()
            .map(|p| {
                (
                    p.peer_id.clone(),
                    PeerMessageStats {
                        dm_count: i64::try_from(
                            self.dm_messages.get(&p.peer_id).map_or(0, VecDeque::len),
                        )
                        .unwrap_or(0),
                        broadcast_sent_to_peer: i64::try_from(
                            self.broadcast_sent_to_peer
                                .get(&p.peer_id)
                                .copied()
                                .unwrap_or(0),
                        )
                        .unwrap_or(0),
                    },
                )
            })
            .collect();

        let devices: Vec<ContactDeviceInput> = self
            .peers
            .iter()
            .map(|p| ContactDeviceInput {
                peer_id: p.peer_id.clone(),
                first_seen: p.first_seen.clone(),
                last_seen: p.last_seen.clone(),
                received_nickname: self.received_nicknames.get(&p.peer_id).cloned(),
                local_nickname: self.local_nicknames.get(&p.peer_id).cloned(),
            })
            .collect();

        let device_display_names: HashMap<String, String> = self
            .peers
            .iter()
            .map(|p| {
                (
                    p.peer_id.clone(),
                    p2p_app::get_peer_display_name_or_short(&p.peer_id),
                )
            })
            .collect();

        let peer_ids: Vec<String> = self.peers.iter().map(|p| p.peer_id.clone()).collect();
        let peer_user: HashMap<String, String> =
            p2p_app::identity::find_user_ids_for_peers(&peer_ids).unwrap_or_default();
        let mut user_ids: Vec<String> = peer_user.values().cloned().collect();
        user_ids.sort();
        user_ids.dedup();
        let users = p2p_app::identity::find_users(&user_ids).unwrap_or_default();
        let overrides: HashMap<String, String> = p2p_app::get_local_peer_id()
            .ok()
            .and_then(|id| {
                p2p_app::identity::find_user_id_for_peer(&id.to_string())
                    .ok()
                    .flatten()
            })
            .and_then(|owner| p2p_app::identity::list_contacts(&owner).ok())
            .map_or_default(|contacts| {
                contacts
                    .into_iter()
                    .filter_map(|c| c.nickname_override.map(|n| (c.contact_user_id, n)))
                    .collect()
            });

        self.contacts = p2p_app::contacts::build_contact_rows(
            &devices,
            &device_display_names,
            &peer_user,
            &users,
            &overrides,
            &stats,
        );
    }
}
