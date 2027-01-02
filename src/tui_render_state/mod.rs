//! TUI rendering state abstraction for testing
//!
//! This module provides a render state that can be used by both the binary
//! and integration tests. The binary uses `AppState`, tests use this abstraction.

use crate::PeerRecord;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// Render-side mirror of the message-search results overlay: the query that
/// produced the hits, one preview line per hit (`preview_line` output) and
/// the highlighted hit.
#[derive(Clone, Debug, Default)]
pub struct MessageSearchView {
    /// The submitted query (shown in the overlay title).
    pub query: String,
    /// Canonical transcript preview per hit, oldest-first.
    pub lines: Vec<String>,
    /// Highlighted hit index (`j`/`k` move it, Enter jumps to it).
    pub cursor: usize,
}

/// Minimum state needed to render a TUI frame
#[derive(Clone, Debug)]
pub struct TuiRenderState {
    /// Names of tabs for display (Chat, Contacts, Log, plus DM tabs)
    pub tab_titles: Vec<String>,
    /// Currently active tab index
    pub active_tab: usize,
    /// Broadcast messages in chat tab
    pub messages: VecDeque<String>,
    /// Device ID of each message sender (None = sent by local user)
    pub message_device_ids: VecDeque<Option<String>>,
    /// Message IDs for sent messages (None if from other peers)
    pub message_ids: VecDeque<Option<String>>,
    /// Receipt status for broadcast messages: `peer_id` -> (`msg_id` -> timestamp)
    pub broadcast_receipts: HashMap<String, HashMap<String, f64>>,
    /// Aggregated reaction chips by wire `msg_id` (US-008).
    pub reactions: HashMap<String, Vec<crate::reactions::ReactionSummary>>,
    /// Known peers (the raw device list backing `contacts`)
    pub peers: Vec<PeerRecord>,
    /// Canonical Contacts-tab rows (from `contacts::build_contact_rows`).
    /// The Contacts tab renders these; `peers` stays only as the device input.
    /// While a search is active this is the filtered view.
    pub contacts: Vec<crate::contacts::ContactRow>,
    /// Unfiltered canonical Contacts rows. Peer Info reads stats from here so
    /// hiding a row in the Contacts search never blanks its stats.
    pub contacts_all: Vec<crate::contacts::ContactRow>,
    /// Unfiltered Contacts count while a search query is applied, `None` when
    /// no filter is active. The renderer shows `Contacts (visible/total)` and a
    /// `No contacts match.` hint when this is `Some` (mirroring Flutter); using
    /// `Option` makes an active search without a known total unrepresentable.
    pub contact_search_total: Option<usize>,
    /// Pending incoming friend requests waiting for an explicit decision.
    pub pending_friend_request_count: usize,
    /// Display label for the current pending friend request, if any.
    pub pending_friend_request_from: Option<String>,
    /// Contact IDs expanded into their device sub-rows on the Contacts tab.
    pub expanded_contact_ids: std::collections::HashSet<String>,
    /// Peers muted on this install (US-054), shown on the Peer Info tab.
    pub blocked_peers: std::collections::HashSet<String>,
    /// How many broadcasts *we* sent to each peer (bulk-loaded from
    /// `broadcast_recipients`), driving the peers-table "Broadcast" column.
    pub broadcast_sent_to_peer: HashMap<String, usize>,
    /// Peer IDs currently connected (subset of `peers`)
    pub connected_device_ids: std::collections::HashSet<String>,
    /// Direct messages per peer
    pub dm_messages: BTreeMap<String, VecDeque<String>>,
    /// Message IDs for DMs per peer
    pub dm_message_ids: BTreeMap<String, VecDeque<Option<String>>>,
    /// DM receipt status per peer: (`source_peer`, timestamp)
    pub dm_receipts: HashMap<String, (String, f64)>,
    /// Wire ids of our own sent DMs a recipient marked as read (kind-2).
    pub dm_seen: std::collections::HashSet<String>,
    /// Device IDs currently showing a live typing indicator (US-009).
    pub typing_device_ids: std::collections::HashSet<String>,
    /// Current input text in message box
    pub input_text: String,
    /// Logs shown in the debug tab
    pub log_messages: VecDeque<String>,
    /// What the shared text input is currently capturing (chat/nickname/group).
    pub input_mode: crate::InputMode,
    /// Peer ID being edited (when `input_mode` is [`crate::InputMode::EditingNickname`])
    pub nickname_device_id: String,
    /// Display label of the user contact whose owner-side nickname is being
    /// edited (`None` outside the Contacts-tab nickname prompt).
    pub contact_nickname_target: Option<String>,
    /// Whether mouse is captured (for text input)
    pub mouse_capture: bool,
    /// Message-search results overlay (TUI `Ctrl+F`); `None` when no search
    /// is shown. `lines` are canonical transcript previews (`preview_line`).
    pub message_search: Option<MessageSearchView>,
    /// Whether the terminal delivers kitty-keyboard encoding (selects the
    /// Peer-Info shortcut hint: Ctrl+I vs Ctrl+P on a Direct tab)
    pub kitty_keyboard_active: bool,
    /// Optional popup message to display
    pub popup: Option<String>,
    /// Canonical quoted header of the active conversation's reply draft.
    pub reply_preview: Option<String>,
    /// Explicitly selected transcript row of the active conversation, resolved
    /// against the current transcript. `None` means the verbs fall back to the
    /// newest row and no row is highlighted.
    pub message_selection_index: Option<usize>,
    /// Known groups with member counts (for the Groups list tab)
    pub group_summaries: Vec<crate::groups::GroupSummary>,
    /// Group messages per group: formatted display strings
    pub group_messages: BTreeMap<String, VecDeque<String>>,
    /// Message IDs for group messages per group
    pub group_message_ids: BTreeMap<String, VecDeque<Option<String>>>,
    /// Sender peer ID for each group message (None = sent by local user)
    pub group_message_device_ids: BTreeMap<String, VecDeque<Option<String>>>,
    /// Scroll state per group chat: (offset, `auto_scroll`)
    pub group_scroll_state: BTreeMap<String, (usize, bool)>,
    /// Unread group messages per group while that chat is scrolled up
    pub group_unread_count: BTreeMap<String, usize>,
    /// Index of selected group in the Groups list tab
    pub group_selection: usize,
    /// Known file shares (owned and accepted) for the read-only Shares tab.
    pub shares: Vec<crate::shares::Share>,
    /// Highlighted share in the Shares list.
    pub share_selection: usize,
    /// Highlighted grant in the selected share's detail pane.
    pub share_grant_selection: usize,
    /// Highlighted manifest file in the selected share's detail pane.
    pub share_manifest_selection: usize,
    /// Manifest paths marked for deletion on the Shares tab.
    pub share_deleted_paths: BTreeSet<String>,
    /// Grants by share id, used by the Shares tab detail pane.
    pub share_grants: HashMap<String, Vec<crate::shares::ShareGrant>>,
    /// Action label of the active grant prompt, when one is open.
    pub share_grant_action: Option<&'static str>,
    /// Selected access mode while adding a grant; `None` outside the prompt.
    pub share_grant_mode: Option<crate::shares::ShareMode>,
    /// Latest share-lane event (offer/update/rejection), shown on the Shares
    /// tab so swarm activity is visible without the Log tab.
    pub share_event_notice: Option<String>,
    /// Connected peers in canonical order, used by the Shares network pane.
    pub share_device_ids: Vec<String>,
    /// Highlighted connected peer for Shares network actions.
    pub share_device_selection: usize,
    /// Offers advertised by peers and not yet accepted into the local list.
    pub discovered_shares: Vec<crate::shares::DiscoveredShare>,
    /// Highlighted advertised offer on the Shares tab.
    pub share_discovery_selection: usize,
    /// Scroll offset for chat tab
    pub chat_scroll_offset: usize,
    /// Whether chat tab and log tab auto-scroll to bottom
    pub auto_scroll: crate::AutoScrollFlags,
    /// Number of broadcast messages that arrived while not at the bottom
    pub chat_unread_count: usize,
    /// Scroll offset for the log tab
    pub log_scroll_offset: usize,
    /// Scroll state per DM peer: (offset, `auto_scroll`)
    pub dm_scroll_state: BTreeMap<String, (usize, bool)>,
    /// Unread DMs per peer while that conversation is scrolled up
    pub dm_unread_count: BTreeMap<String, usize>,
    /// Scroll state for DM+broadcast view per peer
    pub dm_broadcast_scroll_state: BTreeMap<String, (usize, bool)>,
    /// Index of selected peer in peer list
    pub peer_selection: usize,
    /// Active sort column for the peer list (0=Name,1=DM,2=Broadcast,3=Last Seen,4=First Seen)
    pub peer_sort_column: usize,
    /// Whether the peer list is sorted ascending on the active column
    pub peer_sort_ascending: bool,
    /// First visible row of the peer table (scrolling viewport)
    pub peer_table_offset: usize,
    /// Map of peer ID -> local nickname set for that peer
    pub local_nicknames: HashMap<String, String>,
    /// Map of peer ID -> nickname received/announced by that peer
    pub received_nicknames: HashMap<String, String>,
    /// Current local nickname (for Settings tab)
    pub own_nickname: String,
    /// Local peer ID (for Settings tab)
    pub local_peer_id: String,
    /// Database URL (for Settings tab)
    pub db_url: String,
    /// Current DB encryption mode (Settings tab)
    pub db_encryption_mode: String,
    /// Platform label, e.g. "Terminal (linux)" (for Settings tab)
    pub platform: String,
    /// Network size classification, e.g. "Small" (for Settings tab)
    pub network_size: String,
    /// Live network diagnostics snapshot (interfaces, reachability, DHT/relay).
    pub network: crate::net_diag::NetworkDetails,
    /// Persisted bootstrap/relay multiaddrs (Settings tab).
    pub network_peers: Vec<crate::network_config::NetworkPeer>,
    /// Canonical palette used by every renderer (US-025/US-026). Snapshotted
    /// from Rust settings so the TUI and Flutter share one colour definition.
    pub palette: crate::theme::Palette,
    /// Highlighted row in the Settings network-peers list.
    pub network_peer_selection: usize,
    /// Kind captured by the active add prompt (`None` = not adding), used by
    /// the input-section title.
    pub network_peer_kind: Option<String>,
    /// Epoch seconds of last peer disconnect, if any (for Settings tab)
    pub last_connection_lost: Option<f64>,
    /// Peer ID we last disconnected from, if any (for Settings tab)
    pub last_connection_peer: Option<String>,
    /// This install's user ID (None before provisioning) — Settings tab
    pub own_user_id: Option<String>,
    /// Devices bound into this install's user: `(peer_id, bound_at)` —
    /// Settings tab
    pub own_user_devices: Vec<(String, String)>,
}

impl Default for TuiRenderState {
    fn default() -> Self {
        Self::new()
    }
}

impl TuiRenderState {
    /// Creates a new empty [`TuiRenderState`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            tab_titles: vec![
                "Chat".into(),
                "Contacts".into(),
                "Groups".into(),
                "Log".into(),
                "Settings".into(),
                "Shares".into(),
            ],
            active_tab: 0,
            messages: VecDeque::new(),
            message_device_ids: VecDeque::new(),
            message_ids: VecDeque::new(),
            broadcast_receipts: HashMap::new(),
            reactions: HashMap::new(),
            peers: Vec::new(),
            contacts: Vec::new(),
            contacts_all: Vec::new(),
            contact_search_total: None,
            pending_friend_request_count: 0,
            pending_friend_request_from: None,
            expanded_contact_ids: std::collections::HashSet::new(),
            blocked_peers: std::collections::HashSet::new(),
            broadcast_sent_to_peer: HashMap::new(),
            connected_device_ids: std::collections::HashSet::new(),
            dm_messages: BTreeMap::new(),
            dm_message_ids: BTreeMap::new(),
            dm_receipts: HashMap::new(),
            dm_seen: std::collections::HashSet::new(),
            typing_device_ids: std::collections::HashSet::new(),
            group_summaries: Vec::new(),
            group_messages: BTreeMap::new(),
            group_message_ids: BTreeMap::new(),
            group_message_device_ids: BTreeMap::new(),
            group_scroll_state: BTreeMap::new(),
            group_unread_count: BTreeMap::new(),
            group_selection: 0,
            shares: Vec::new(),
            share_grants: HashMap::new(),
            share_selection: 0,
            share_grant_selection: 0,
            share_manifest_selection: 0,
            share_deleted_paths: BTreeSet::new(),
            share_grant_action: None,
            share_grant_mode: None,
            share_event_notice: None,
            share_device_ids: Vec::new(),
            share_device_selection: 0,
            discovered_shares: Vec::new(),
            share_discovery_selection: 0,
            input_text: String::new(),
            log_messages: VecDeque::new(),
            input_mode: crate::InputMode::Chat,
            message_search: None,
            nickname_device_id: String::new(),
            contact_nickname_target: None,
            mouse_capture: false,
            kitty_keyboard_active: false,
            popup: None,
            reply_preview: None,
            message_selection_index: None,
            chat_scroll_offset: 0,
            auto_scroll: crate::AutoScrollFlags {
                chat: true,
                log: true,
            },
            chat_unread_count: 0,
            log_scroll_offset: 0,
            dm_scroll_state: BTreeMap::new(),
            dm_unread_count: BTreeMap::new(),
            dm_broadcast_scroll_state: BTreeMap::new(),
            peer_selection: 0,
            peer_sort_column: 3,
            peer_sort_ascending: false,
            peer_table_offset: 0,
            own_nickname: String::new(),
            local_peer_id: String::new(),
            db_url: String::new(),
            db_encryption_mode: String::new(),
            platform: String::new(),
            network_size: String::new(),
            network: crate::net_diag::NetworkDetails::default(),
            network_peers: Vec::new(),
            palette: crate::theme::Palette::default(),
            network_peer_selection: 0,
            network_peer_kind: None,
            last_connection_lost: None,
            last_connection_peer: None,
            own_user_id: None,
            own_user_devices: Vec::new(),
            local_nicknames: HashMap::new(),
            received_nicknames: HashMap::new(),
        }
    }

    /// True while a modal prompt owns the shared input. Mirrors
    /// [`crate::InputMode::is_modal_editor`] so both renderers and input gates
    /// agree on which modes keep the keyboard.
    #[must_use]
    pub const fn is_modal_editor(&self) -> bool {
        self.input_mode.is_modal_editor()
    }

    /// True while the shared text input captures a nickname edit (own, per-peer
    /// announced, or a peer's local display name).
    #[must_use]
    pub const fn is_editing_nickname(&self) -> bool {
        matches!(
            self.input_mode,
            crate::InputMode::EditingNickname | crate::InputMode::EditingLocalNickname
        )
    }

    /// True while the shared input captures a local edit of a sent message.
    #[must_use]
    pub const fn is_editing_message(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::EditingMessage)
    }

    /// True while the shared input captures a reaction emoji (US-008).
    #[must_use]
    pub const fn is_adding_reaction(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::AddingReaction)
    }

    /// True while the shared input captures a private-share grant user id.
    #[must_use]
    pub const fn is_editing_share_grant(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::EditingShareGrant)
    }

    /// True while the editor sets the local display name of `nickname_device_id`.
    #[must_use]
    pub const fn is_editing_local_nickname(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::EditingLocalNickname)
    }

    /// True while the editor sets a user contact's owner-side display name.
    #[must_use]
    pub const fn is_editing_contact_nickname(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::EditingContactNickname)
    }

    /// True while the shared text input captures a group name.
    #[must_use]
    pub const fn is_creating_group(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::CreatingGroup)
    }
    /// True while the shared input captures a peer ID / multiaddr to dial.
    #[must_use]
    pub const fn is_dialing_peer(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::DialingPeer)
    }

    /// True while the shared input captures a public `PeerId` to look up.
    #[must_use]
    pub const fn is_looking_up_peer(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::LookingUpPeer)
    }

    /// True while the shared input captures a bootstrap/relay multiaddr.
    #[must_use]
    pub const fn is_adding_network_peer(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::AddingNetworkPeer)
    }

    /// True while the shared input captures the public-DHT IP allow-list.
    #[must_use]
    pub const fn is_editing_public_dht_addresses(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::EditingPublicDhtAddresses)
    }

    /// True while the shared text input captures a Contacts search query.
    #[must_use]
    pub const fn is_searching_contacts(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::SearchingContacts)
    }

    /// True while the shared text input captures a message-search query.
    #[must_use]
    pub const fn is_searching_messages(&self) -> bool {
        matches!(self.input_mode, crate::InputMode::SearchingMessages)
    }

    /// Create with sample data for testing
    #[must_use]
    pub fn with_sample_data() -> Self {
        let mut messages = VecDeque::new();
        messages.push_back("[You] Hello world".into());
        messages.push_back("[Peer1] How are you?".into());
        messages.push_back("[You] I'm good!".into());

        let peers = vec![
            PeerRecord {
                peer_id: "12D3KooWH123456".into(),
                first_seen: "Alice".into(),
                last_seen: "Online".into(),
            },
            PeerRecord {
                peer_id: "12D3KooWH789012".into(),
                first_seen: "Bob".into(),
                last_seen: "Online".into(),
            },
        ];

        let mut dm_messages = BTreeMap::new();
        dm_messages.insert("Alice".into(), VecDeque::new());
        let mut dm_message_ids = BTreeMap::new();
        dm_message_ids.insert("Alice".into(), VecDeque::new());

        let mut state = Self {
            tab_titles: vec![
                "Chat".into(),
                "Contacts".into(),
                "Log".into(),
                "DM: Alice".into(),
            ],
            messages,
            peers,
            dm_messages,
            dm_message_ids,
            ..Self::new()
        };
        state.contacts = contacts_for_peers(&state.peers);
        state.contacts_all = state.contacts.clone();
        state.connected_device_ids = state.peers.iter().map(|p| p.peer_id.clone()).collect();
        state
    }

    /// Add a message to chat (`peer_id` of `None` means local user)
    pub fn add_message(&mut self, msg: impl Into<String>) {
        self.messages.push_back(msg.into());
        self.message_device_ids.push_back(None);
    }

    /// Add a peer
    pub fn add_peer(
        &mut self,
        peer_id: impl Into<String>,
        first_seen: impl Into<String>,
        last_seen: impl Into<String>,
    ) {
        self.peers.push(PeerRecord {
            peer_id: peer_id.into(),
            first_seen: first_seen.into(),
            last_seen: last_seen.into(),
        });
        self.contacts = contacts_for_peers(&self.peers);
        self.contacts_all = self.contacts.clone();
    }

    /// Add a DM message for a peer
    pub fn add_dm_message(&mut self, peer: impl Into<String>, msg: impl Into<String>) {
        let peer = peer.into();
        let entry = self.dm_messages.entry(peer).or_default();
        entry.push_back(msg.into());
    }
}

mod helpers;
use helpers::contacts_for_peers;
pub use helpers::{
    broadcast_receipt_prefix, calc_visible_list_items, calc_visible_strings, count_lines,
    dm_receipt_prefix, dm_seen_suffix, get_tab_content, list_item_lines, max_list_scroll_offset,
    reaction_suffix, reveal_list_item_offset, row_to_visible_index, selected_visible_index,
};

#[cfg(test)]
#[path = "../../tests/unit/unit_tui_render_state.rs"]
mod tests;
