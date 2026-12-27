use crate::mobile_api;
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsLocationMessageParams {
    pub content: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseLocationIntervalParams {
    pub text: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationSessionParams {
    pub started_at: f64,
    pub mode: String,
    pub duration_secs: Option<u32>,
    pub now: f64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationSendDueParams {
    pub last_sent_at: Option<f64>,
    pub now: f64,
    pub interval_secs: u32,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationQueryDueParams {
    pub last_query_at: Option<f64>,
    pub now: f64,
    pub interval_secs: u32,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadLocationTrackParams {
    pub peer_id: String,
    #[serde(default)]
    pub from_text: Option<String>,
    #[serde(default)]
    pub to_text: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationGpxParams {
    pub points: Vec<crate::location::LocationTrackPoint>,
    pub device_label: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationTrackUrlParams {
    pub points: Vec<crate::location::LocationTrackPoint>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationTrackPointRowsParams {
    pub points: Vec<crate::location::LocationTrackPoint>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendLocationParams {
    pub selected_peer_ids: Vec<String>,
    pub all_devices: bool,
    pub body: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebAccelerationParams {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub threshold: Option<f64>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebLocationUnavailableParams {
    pub secure_context: bool,
    pub permission_granted: bool,
}

/// Web JSON mirror of the flat FRB location-share DTO (camelCase on the wire).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLocationMessageParams {
    pub latitude: f64,
    pub longitude: f64,
    pub accuracy: f64,
    pub mode: String,
    pub duration_secs: Option<u32>,
    pub sensor_interval_secs: u32,
    pub send_interval_secs: u32,
    pub motion_gate: bool,
    pub session_id: String,
    pub sequence: u32,
    pub is_final: bool,
}

impl From<BuildLocationMessageParams> for crate::location::LocationShareInput {
    fn from(p: BuildLocationMessageParams) -> Self {
        Self {
            latitude: p.latitude,
            longitude: p.longitude,
            accuracy: p.accuracy,
            mode: p.mode,
            duration_secs: p.duration_secs,
            sensor_interval_secs: p.sensor_interval_secs,
            send_interval_secs: p.send_interval_secs,
            motion_gate: p.motion_gate,
            session_id: p.session_id,
            sequence: p.sequence,
            is_final: p.is_final,
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBindingParams {
    pub peer_id: String,
    pub device_pubkey: Vec<u8>,
}

/// Answer a signed friend request; `responder` is the inviter's peer id from the
/// event, which Rust matches against the stored invite sender before signing.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestDecisionParams {
    pub request_id: String,
    pub responder: String,
    pub accepted: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallSignalParams {
    pub peer_id: String,
    pub call_id: String,
    pub kind: String,
}

/// Open the Rust-owned voice session for an accepted call (calls lane, US-044).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartCallMediaParams {
    pub call_id: String,
    pub peer_id: String,
}

/// One 16 kHz mono PCM block from the local audio adapter.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendCallMediaParams {
    pub call_id: String,
    pub pcm: Vec<i16>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallMediaMuteParams {
    pub muted: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatTimeParams {
    pub dt: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NameOriginParams {
    pub local_nickname: Option<String>,
    pub received_nickname: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsAtBottomParams {
    pub scroll_offset: usize,
    pub total: usize,
    pub visible: usize,
}

/// The Flutter chat-row fields the canonical reply-draft rule reads.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplyDraftParams {
    pub msg_id: Option<String>,
    pub sender_nickname: Option<String>,
    pub peer_id: Option<String>,
    pub content: String,
    #[serde(default)]
    pub attachment: Option<crate::mobile_node::MobileAttachment>,
}

/// Canonical quoted header for a reply snapshot.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotedHeaderParams {
    pub reply: crate::reply::ReplyRef,
}

/// Canonical sender label for a message row or reply snapshot.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageSenderLabelParams {
    pub sender_nickname: Option<String>,
    pub peer_id: Option<String>,
    #[serde(default)]
    pub is_own: bool,
}

/// Format one copied message block for the clipboard.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatClipboardMessageParams {
    pub sender_nickname: Option<String>,
    pub peer_id: Option<String>,
    #[serde(default)]
    pub is_own: bool,
    pub content: String,
    #[serde(default)]
    pub edited: bool,
    pub timestamp: String,
    #[serde(default)]
    pub reply: Option<crate::reply::ReplyRef>,
    #[serde(default)]
    pub attachment_name: Option<String>,
    #[serde(default)]
    pub attachment_size: Option<u64>,
}

/// Join log lines for clipboard/export.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatLogsForCopyParams {
    #[serde(default)]
    pub logs: Vec<String>,
}

/// Sort request for the contacts table.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortContactsParams {
    pub contacts: Vec<mobile_api::ContactSortInput>,
    pub sort_column: u32,
    pub ascending: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortPeerIdsParams {
    pub peer_ids: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CircuitListenAddrsParams {
    pub listen_addrs: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectConnectedPeerParams {
    pub peer_ids: Vec<String>,
    pub preferred: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SortDevicesParams {
    pub devices: Vec<mobile_api::MobileDeviceInfo>,
}
