//! JSON parameter shapes for the web frontend (`docs/web_frontend.md`).
//!
//! One struct per FRB-exposed function that takes arguments, mirroring Dart's
//! named arguments in camelCase on the wire. Kept apart from the dispatch arms
//! in [`super::methods`] so the router stays about routing; that module reports
//! `invalid params:` when a frame does not match its method's shape.

use crate::mobile_api;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Parse a frame's `params` payload into a specific method's argument shape.
pub fn parse<T: DeserializeOwned>(params: Value) -> Result<T, String> {
    serde_json::from_value(params).map_err(|e| format!("invalid params: {e}"))
}

// --- Parameter shapes (camelCase on the wire) ---

/// `startNode` takes a named argument (`dbPath`) on both FRB and Dart, so the
/// web arm must accept an object rather than a bare string.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartNodeParams {
    pub db_path: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitParams {
    pub limit: i64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerLimitParams {
    pub peer_id: String,
    pub limit: i64,
}

/// Local-only delete of one sent message (`isGroup` selects the table).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMessageParams {
    pub message_id: i32,
    pub is_group: bool,
}

/// Local-only edit of one sent message (`isGroup` selects the table).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditMessageParams {
    pub message_id: i32,
    pub is_group: bool,
    pub content: String,
}

/// History search over one conversation: `group_id` wins, then `peer_id`,
/// both absent means the broadcast chat.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchChatMessagesParams {
    pub peer_id: Option<String>,
    pub group_id: Option<String>,
    pub query: String,
    pub limit: i64,
}

/// Image-thumbnail decision for one attachment descriptor.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentIsImageParams {
    pub mime: Option<String>,
    pub name: String,
}

/// Group read receipt (kind-4 "seen"): viewed group message id.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkGroupSeenParams {
    pub group_id: String,
    pub msg_id: String,
}

/// Batched seen lookup (kind-2 ids among the sent messages given).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmSeenMessageIdsParams {
    pub msg_ids: Vec<String>,
}

/// Read receipt for one DM (fire-and-forget; sent only when enabled).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkDmSeenParams {
    pub peer_id: String,
    pub msg_id: String,
}

/// Settings toggle for sending read receipts ("seen", kind 2).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadReceiptsParams {
    pub enabled: bool,
}

/// Transcript export over one conversation: same scope rule as search
/// (`group_id` wins, then `peer_id`, both absent = broadcast chat).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportChatTranscriptParams {
    pub peer_id: Option<String>,
    pub group_id: Option<String>,
    pub limit: i64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupLimitParams {
    pub group_id: String,
    pub limit: i64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerIdParams {
    pub peer_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypingParams {
    pub peer_id: String,
    pub is_typing: bool,
}

/// Toggle a reaction on a message (US-008).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionParams {
    pub msg_id: String,
    pub emoji: String,
}

/// Fetch aggregated reactions for one message (US-008).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MsgIdParams {
    pub msg_id: String,
}

/// Validate a reaction token from the Flutter "Custom…" dialog.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiParams {
    pub emoji: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerNickParams {
    pub peer_id: String,
    pub nickname: String,
}

/// Owner-side contact nickname set: the caller supplies only the contact and
/// the optional override; the owner is derived in Rust.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactNicknameParams {
    pub contact_user_id: String,
    pub nickname: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupIdParams {
    pub group_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserIdParams {
    pub user_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NameParams {
    pub name: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerCountParams {
    pub peer_count: i64,
}

/// Outgoing message with an optional attachment descriptor already stored via
/// `/api/upload`. Client-supplied server-local paths are deliberately not
/// accepted: the web surface never reads files off the server's filesystem.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendParams {
    pub content: String,
    #[serde(default)]
    pub attachment: Option<crate::files::MessageAttachment>,
    #[serde(default)]
    pub reply_to: Option<crate::ReplyRef>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendDmParams {
    pub peer_id: String,
    pub content: String,
    #[serde(default)]
    pub attachment: Option<crate::files::MessageAttachment>,
    #[serde(default)]
    pub reply_to: Option<crate::ReplyRef>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendGroupParams {
    pub group_id: String,
    pub content: String,
    #[serde(default)]
    pub attachment: Option<crate::files::MessageAttachment>,
    #[serde(default)]
    pub reply_to: Option<crate::ReplyRef>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveIncomingParams {
    pub content: String,
    pub peer_id: String,
    pub is_direct: bool,
    pub nickname: Option<String>,
    /// Live round-trip latency of the event (decorates the reply only).
    #[serde(default)]
    pub latency: Option<String>,
    /// Stable wire id of the incoming row, persisted for future replies.
    #[serde(default)]
    pub msg_id: Option<String>,
    /// Immutable reply snapshot carried by the live event (US-006).
    #[serde(default)]
    pub reply_to: Option<crate::ReplyRef>,
    /// Rust-built file descriptor from the live event (files lane §12). The
    /// browser only echoes the `MobileAttachment` it received; Rust converts it
    /// to the canonical store descriptor before persisting.
    #[serde(default)]
    pub attachment: Option<crate::mobile_node::MobileAttachment>,
    /// Whether the live DM arrived sealed end to end (US-042).
    #[serde(default)]
    pub encrypted: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DialParams {
    pub address: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateDirectInviteParams {
    pub addresses: Vec<String>,
    pub validity_secs: u64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptDirectInviteParams {
    pub invite: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPeerParams {
    pub kind: String,
    pub multiaddr: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdParams {
    pub id: i32,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortIdTailParams {
    pub id: String,
    pub max: usize,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLineParams {
    pub value: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanOnlyParams {
    pub enabled: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DhtModeParams {
    pub mode: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicDhtEnabledParams {
    pub enabled: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicDhtAddressesParams {
    pub addresses: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbEncryptionModeParams {
    pub mode: String,
    #[serde(default)]
    pub passphrase: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeParams {
    pub dark: bool,
    pub accent_name: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettingsParams {
    pub sound: bool,
    pub desktop: bool,
}

mod location;
pub use location::*;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterContactsParams {
    pub contacts: Vec<mobile_api::ContactFilterInput>,
    pub query: String,
}

mod shares;
pub use shares::*;
