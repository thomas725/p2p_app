//! Prompt and editor state structs for the TUI.

pub struct DeviceBindingPrompt {
    pub device_id: String,
    pub device_pubkey: Vec<u8>,
}

/// A signed friend invite awaiting an explicit accept/decline (phase 3).
#[derive(Clone)]
pub struct FriendRequestPrompt {
    pub request_id: String,
    pub device_id: String,
    pub display_label: Option<String>,
    /// Rust-owned notice from the incoming event, including any unverified
    /// account hint. Frontends render it verbatim instead of rebuilding text.
    pub notice: String,
}

/// A group the user asked to leave, pending a `y`/Enter confirmation.
#[derive(Clone)]
pub struct GroupLeavePrompt {
    pub group_id: String,
    pub display_name: String,
}

/// A sent message the user asked to hide locally (US-005), pending confirmation.
///
/// The tab identifies the conversation whose aligned queues hold the row, the
/// id selects it in the DB, and the preview is shown in the confirmation popup.
#[derive(Clone, Debug)]
pub struct DeleteMessagePrompt {
    pub message_id: i32,
    pub is_group: bool,
    pub preview: String,
    pub tab_content: p2p_app::tui_tabs::TabContent,
}

/// A share the user asked to delete locally, pending confirmation. The id and
/// display name are captured when the prompt opens so a later view change can
/// never retarget the write.
#[derive(Clone, Debug)]
pub struct ShareDeletePrompt {
    pub share_id: String,
    pub name: String,
}

/// A symlinked explicit share-file add awaiting the user's confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareSymlinkOverridePrompt {
    pub share_id: String,
    pub source: String,
}

/// The sent message whose body the shared editor is replacing (US-005).
#[derive(Clone, Debug)]
pub struct EditMessagePrompt {
    pub message_id: i32,
    pub is_group: bool,
    pub tab_content: p2p_app::tui_tabs::TabContent,
}

/// The message being reacted to in the shared emoji editor (US-008). Only the
/// wire `msg_id` is needed: `reactions` is keyed by it across all chat kinds.
#[derive(Clone, Debug)]
pub struct ReactionPrompt {
    pub msg_id: String,
}

/// Share captured for a modal share editor. `InputMode` distinguishes binding
/// a local folder, adding explicit files and renaming one entry, so one target
/// slot can serve all three without letting a reload or cursor move retarget a
/// write. `entry_path` is set only by the rename editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharePromptTarget {
    pub share_id: String,
    pub entry_path: Option<String>,
}

/// The user contact whose owner-side nickname the shared editor changes.
///
/// Both the stable user id and the current display label are captured when the
/// prompt opens. The id is the write target; the label is only rendered in the
/// input title, so a selection change cannot silently retarget the write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactNicknamePrompt {
    /// Stable `user_id` of the contact (`ContactRow::contact_id` for user rows).
    pub contact_user_id: String,
    /// Current Rust-resolved display name shown in the editor title.
    pub display_name: String,
}

/// What the share-grant editor is doing. The mode belongs to the add action
/// only; a revoke prompt carries the user id it will remove so the typed text
/// is only a confirmation, never the authority for the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareGrantAction {
    /// Add or upgrade one user's access with the selected canonical mode.
    Add { mode: p2p_app::shares::ShareMode },
    /// Revoke an existing grant for this verified user id.
    Revoke { user_id: String },
}

/// The share whose grant the shared editor is changing (Flutter parity).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareGrantPrompt {
    pub share_id: String,
    pub action: ShareGrantAction,
}
