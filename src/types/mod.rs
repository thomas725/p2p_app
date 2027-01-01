//! Core type definitions for application events and commands

use crate::reply::ReplyRef;

mod swarm_command;
mod swarm_event;

pub use swarm_command::SwarmCommand;
pub use swarm_event::SwarmEvent;

/// String-keyed map with the standard [`RandomState`] hasher.
///
/// The app-wide map convention: every keyed lookup in this codebase is keyed
/// by a peer id, group id, or display name (all `String`), so the few dozen
/// signatures that take a `HashMap` name the hasher once here instead of
/// spelling `RandomState` at every call site. This is what the `implicit_hasher`
/// pedantic lint demands of those signatures.
///
/// [`RandomState`]: std::collections::hash_map::RandomState
pub type StringMap<V> =
    std::collections::HashMap<String, V, std::collections::hash_map::RandomState>;

/// String set with the standard [`RandomState`] hasher.
///
/// [`RandomState`]: std::collections::hash_map::RandomState
pub type StringSet = std::collections::HashSet<String, std::collections::hash_map::RandomState>;

/// What the shared single-line text input is currently capturing.
///
/// The TUI state (`AppState`) and the render-state mirror (`TuiRenderState`)
/// agree on this so input gates and hints behave identically in both layers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    /// Ordinary chat/command input for the active tab.
    #[default]
    Chat,
    /// Capturing a nickname edit (own nickname or a DM partner's).
    EditingNickname,
    /// Capturing the local display name this install shows for a peer
    /// (`peers.peer_local_nickname`), edited from a Peer Info tab.
    EditingLocalNickname,
    /// Capturing the owner-side display name this install uses for a user
    /// contact (`contacts.nickname_override`), edited from the Contacts tab.
    /// An empty submission clears the override.
    EditingContactNickname,
    /// Capturing a replacement body for a sent message edited locally (US-005).
    EditingMessage,
    /// Capturing an emoji token to react with on the selected row (newest if
    /// none selected) (US-008).
    AddingReaction,
    /// Capturing a group name for create/join on the Groups tab.
    CreatingGroup,
    /// Capturing a Contacts-tab search query (filters the contact table).
    SearchingContacts,
    /// Capturing a message-history search query (Ctrl+F on a chat tab; the
    /// scope is the active conversation and the results are listed with a
    /// jump-to-row cursor afterwards).
    SearchingMessages,
    /// Capturing a peer multiaddr to dial (manual peer address entry, US-053).
    DialingPeer,
    /// Capturing a public `PeerId` to look up via Kademlia peer routing.
    LookingUpPeer,
    /// Capturing a bootstrap/relay multiaddr to persist in `network_peers`
    /// (Settings tab; the kind is held in `AppState::network_peer_kind`).
    AddingNetworkPeer,
    /// Capturing a comma-separated IP allow-list for public-DHT announcements
    /// (Settings tab). An empty submission restores "any available".
    EditingPublicDhtAddresses,
    /// Capturing a verified user id for a private-share grant (Shares tab;
    /// the action and mode are held in `AppState::share_grant_prompt`).
    EditingShareGrant,
    /// Capturing a display name for a new private share (Shares tab). The
    /// share is created through the canonical Rust store with no local root.
    CreatingShare,
    /// Capturing the real local directory bound to the selected share (Shares
    /// tab). An empty prompt clears the binding; Rust canonicalises and
    /// validates the folder before it is stored.
    BindingShare,
    /// Capturing explicit local file paths to add to the selected share's
    /// manifest (Shares tab). Paths inside the bound folder keep their relative
    /// layout; any other readable regular file is flattened to its basename.
    /// Rust owns symlink/path validation, blob storage and versioning.
    AddingShareFiles,
    /// Capturing a new manifest path for one share entry (Shares tab). The
    /// share id and old path are frozen in `AppState::share_prompt_target`;
    /// Rust validates the rename and rebuilds the revision.
    RenamingShareEntry,
    /// Capturing a `from;to` time filter for a device location-track GPX export
    /// (Direct/DM tab; the source device is held in `AppState::location_export_peer_id`).
    ExportingLocationTrack,
    /// Capturing a signed direct-address invite to verify and dial (Settings/Info tab).
    AcceptingDirectInvite,
}

impl InputMode {
    /// True when a modal prompt owns the shared single-line input.
    ///
    /// `SearchingContacts` is deliberately excluded: it is an inline filter,
    /// so bare Tab still cycles tabs and arrows still navigate the roster while
    /// the query is being edited. Every other mode is a prompt that must keep
    /// the keyboard until Enter commits or Esc cancels it.
    #[must_use]
    pub const fn is_modal_editor(self) -> bool {
        matches!(
            self,
            Self::EditingNickname
                | Self::EditingLocalNickname
                | Self::EditingContactNickname
                | Self::EditingMessage
                | Self::AddingReaction
                | Self::CreatingGroup
                | Self::DialingPeer
                | Self::LookingUpPeer
                | Self::AddingNetworkPeer
                | Self::EditingPublicDhtAddresses
                | Self::EditingShareGrant
                | Self::CreatingShare
                | Self::BindingShare
                | Self::AddingShareFiles
                | Self::RenamingShareEntry
                | Self::ExportingLocationTrack
                | Self::AcceptingDirectInvite
                | Self::SearchingMessages
        )
    }
}

/// Per-tab "keep scrolled to the newest message" toggles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoScrollFlags {
    /// Broadcast chat tab.
    pub chat: bool,
    /// Log tab.
    pub log: bool,
}

/// Clamp a `usize` message count to the signed `i64` domain diesel uses for
/// `LIMIT`.
///
/// Counts are small in practice; an astronomical `usize` (beyond `i64::MAX`)
/// simply clamps to the maximum and loads everything.
#[must_use]
pub fn usize_limit_to_i64(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

#[cfg(test)]
#[path = "../../tests/unit/unit_types.rs"]
mod tests;

/// A formatted display message for the UI layer.
///
/// Carries the rendered text and the sender's peer ID (`None` = sent by local user).
#[derive(Debug, Clone)]
pub struct DisplayMessage {
    /// The rendered text to show in the UI.
    pub text: String,
    /// Peer ID of the sender, or `None` if sent by the local user.
    pub sender_peer_id: Option<String>,
}

/// A device's libp2p peer ID (the UI's "Device ID"; the account is `user_id`).
///
/// New code should name device-scoped ids with this alias. The field name
/// `peer_id` is retained during the staged rename (see
/// `docs/device_id_rename_plan.md`).
pub type DeviceId = String;

/// Peer record with identification and timestamps.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerRecord {
    /// The peer's libp2p peer ID (its device id).
    pub peer_id: DeviceId,
    /// Timestamp (RFC 3339) when this peer was first seen.
    pub first_seen: String,
    /// Timestamp (RFC 3339) when this peer was last seen.
    pub last_seen: String,
}

impl std::fmt::Display for PeerRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.peer_id, self.last_seen)
    }
}

/// Data common to both broadcast and direct messages from the swarm
#[derive(Debug, Clone)]
pub struct MessageEvent {
    /// The message text
    pub content: String,
    /// Sender's peer ID
    pub peer_id: String,
    /// Round-trip latency string, if known
    pub latency: Option<String>,
    /// Sender's nickname, if provided
    pub nickname: Option<String>,
    /// Unique message ID, if present
    pub msg_id: Option<String>,
    /// Attachment descriptor, if the message carries a file (files lane §12)
    pub attachment: Option<crate::files::MessageAttachment>,
    /// True when the body arrived inside an end-to-end envelope (US-042) and
    /// was opened locally; the frontends mark such messages.
    pub encrypted: bool,
    /// Immutable reply snapshot carried on the wire (US-006).
    pub reply_to: Option<ReplyRef>,
}

/// A group message received from a peer over a per-group gossipsub topic
#[derive(Debug, Clone)]
pub struct GroupMessageEvent {
    /// The group this message belongs to
    pub group_id: String,
    /// The message text
    pub content: String,
    /// Sender's peer ID
    pub peer_id: String,
    /// Sender's nickname, if provided
    pub nickname: Option<String>,
    /// Unique message ID, if present
    pub msg_id: Option<String>,
    /// Attachment descriptor, if the message carries a file (files lane §12)
    pub attachment: Option<crate::files::MessageAttachment>,
    /// Immutable reply snapshot carried on the wire (US-006).
    pub reply_to: Option<ReplyRef>,
}

/// Canonical "nickname-only" predicate shared by the swarm handler and every
/// frontend.
///
/// A nickname-only message has no body (ignoring surrounding whitespace), no
/// attachment and no reply, but carries an announced nickname. These are the
/// name-exchange side channel we send on connect (and that peers echo), not
/// chat: they update the peer's nickname and last-seen, but are never
/// persisted or rendered as message rows.
#[must_use]
pub fn is_nickname_only(
    content: &str,
    nickname: Option<&str>,
    has_attachment: bool,
    has_reply: bool,
) -> bool {
    content.trim().is_empty() && nickname.is_some() && !has_attachment && !has_reply
}

impl MessageEvent {
    /// True when this broadcast/DM is a nickname-only name update.
    #[must_use]
    pub fn is_nickname_only(&self) -> bool {
        is_nickname_only(
            &self.content,
            self.nickname.as_deref(),
            self.attachment.is_some(),
            self.reply_to.is_some(),
        )
    }
}

impl GroupMessageEvent {
    /// True when this group message is a nickname-only name update.
    #[must_use]
    pub fn is_nickname_only(&self) -> bool {
        is_nickname_only(
            &self.content,
            self.nickname.as_deref(),
            self.attachment.is_some(),
            self.reply_to.is_some(),
        )
    }
}

/// Maximum broadcast messages to keep in memory (older messages are dropped).
pub const MAX_MESSAGE_HISTORY: usize = 1000;
/// Maximum direct messages to keep per peer conversation.
pub const MAX_DM_HISTORY: usize = 1000;
