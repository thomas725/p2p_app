//! External-transport interop API (storage/mapping; tox send is feature-gated).

use crate::interop::{self, ExternalTransport, InboundMessage};
use serde::Serialize;

/// Stored external message returned to frontends.
#[derive(Debug, Clone, Serialize)]
pub struct ExternalMessageInfo {
    pub id: i32,
    pub transport: String,
    pub external_id: String,
    pub direction: String,
    pub body: String,
    pub sent_at: Option<String>,
    pub created_at: String,
}

impl From<crate::generated::models_queryable::ExternalMessageRow> for ExternalMessageInfo {
    fn from(row: crate::generated::models_queryable::ExternalMessageRow) -> Self {
        Self {
            id: row.id,
            transport: row.transport,
            external_id: row.external_id,
            direction: row.direction,
            body: row.body,
            sent_at: row.sent_at,
            created_at: row.created_at,
        }
    }
}

/// Pending tox msg v3 returned to frontends.
#[derive(Debug, Clone, Serialize)]
pub struct ToxPendingMsgV3Info {
    pub msg_id_hex: String,
    pub friend_number: i32,
    pub body: String,
    pub created_at: String,
    pub last_sent_at: Option<String>,
    pub attempts: i32,
}

impl From<crate::generated::models_queryable::ToxPendingMsgV3Row> for ToxPendingMsgV3Info {
    fn from(row: crate::generated::models_queryable::ToxPendingMsgV3Row) -> Self {
        Self {
            msg_id_hex: row.msg_id_hex,
            friend_number: row.friend_number,
            body: row.body,
            created_at: row.created_at,
            last_sent_at: row.last_sent_at,
            attempts: row.attempts,
        }
    }
}

/// Store an inbound external message (and upsert its contact).
///
/// # Errors
/// Returns an error if the transport is unknown or the database write fails.
pub fn record_inbound_external_message(
    transport: &str,
    external_id: &str,
    display: &str,
    body: &str,
) -> Result<i32, String> {
    let transport = parse_transport(transport)?;
    let msg = InboundMessage {
        from: interop::ExternalIdentity {
            transport,
            external_id: external_id.to_owned(),
            display: display.to_owned(),
        },
        body: body.to_owned(),
    };
    interop::store::record_inbound_external_message(&msg)
}

/// List stored external messages for one contact.
///
/// # Errors
/// Returns an error if the transport is unknown or the database read fails.
pub fn list_external_messages(
    transport: &str,
    external_id: &str,
) -> Result<Vec<ExternalMessageInfo>, String> {
    let transport = parse_transport(transport)?;
    Ok(
        interop::store::list_external_messages(transport, external_id)?
            .into_iter()
            .map(ExternalMessageInfo::from)
            .collect(),
    )
}

/// Save toxcore savedata bytes.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn save_tox_savedata(savedata: &[u8]) -> Result<(), String> {
    interop::store::save_tox_savedata(savedata)
}

/// Load toxcore savedata bytes.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn load_tox_savedata() -> Result<Option<Vec<u8>>, String> {
    interop::store::load_tox_savedata()
}

fn parse_transport(value: &str) -> Result<ExternalTransport, String> {
    match value {
        "tox" => Ok(ExternalTransport::Tox),
        "telegram_bot" => Ok(ExternalTransport::TelegramBot),
        "signal_bridge" => Ok(ExternalTransport::SignalBridge),
        "whatsapp_bridge" => Ok(ExternalTransport::WhatsAppBridge),
        _ => Err(format!("unknown external transport: {value}")),
    }
}

/// Start the in-process tox service (feature `tox`).
///
/// # Errors
/// Returns an error if the service cannot start.
#[cfg(feature = "tox")]
pub fn start_tox_service() -> Result<String, String> {
    crate::interop::service::start_tox_service()
}

/// Stop the in-process tox service (feature `tox`).
///
/// # Errors
/// Returns an error if the service lock is poisoned.
#[cfg(feature = "tox")]
pub fn stop_tox_service() -> Result<(), String> {
    crate::interop::service::stop_tox_service()
}

/// Send a tox 1:1 message via the running tox service.
///
/// # Errors
/// Returns an error if service is not running or send fails.
#[cfg(feature = "tox")]
pub fn tox_send_message(friend_public_key_hex: &str, body: &str) -> Result<(), String> {
    crate::interop::service::tox_service_send(friend_public_key_hex, body)
}

/// Get the running tox service public key.
///
/// # Errors
/// Returns an error if service is not running.
#[cfg(feature = "tox")]
pub fn tox_service_public_key() -> Result<String, String> {
    crate::interop::service::tox_service_public_key()
}

/// Add a tox friend to the running service.
///
/// # Errors
/// Returns an error if service is not running or add fails.
#[cfg(feature = "tox")]
pub fn tox_service_add_friend(friend_public_key_hex: &str) -> Result<u32, String> {
    crate::interop::service::tox_service_add_friend(friend_public_key_hex)
}

/// Bootstrap running tox service against a node.
///
/// # Errors
/// Returns an error if service is not running or bootstrap fails.
#[cfg(feature = "tox")]
pub fn tox_service_bootstrap(host: &str, port: u16, public_key_hex: &str) -> Result<(), String> {
    let bytes = crate::interop::tox::hex_decode(public_key_hex)?;
    let pk: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "public key must be 32 bytes".to_owned())?;
    crate::interop::service::tox_service_bootstrap(host, port, pk)
}

/// Send a tracked tox msg v3 message via the running service; returns msg id hex.
///
/// # Errors
/// Returns an error if service is not running or send fails.
#[cfg(feature = "tox")]
pub fn tox_send_tracked(friend_public_key_hex: &str, body: &str) -> Result<String, String> {
    crate::interop::service::tox_service_send_tracked(friend_public_key_hex, body)
}

/// List pending (unacked) tox msg v3 ids.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn list_tox_pending_msgv3() -> Result<Vec<ToxPendingMsgV3Info>, String> {
    Ok(crate::interop::store::list_tox_pending_msgv3()?
        .into_iter()
        .map(ToxPendingMsgV3Info::from)
        .collect())
}

/// Local tox public key hex when tox interop is enabled and running.
///
/// # Errors
/// Returns an error if the tox service key cannot be read.
#[cfg(feature = "tox")]
pub fn get_tox_public_key() -> Result<Option<String>, String> {
    crate::interop::service::tox_service_public_key().map_or(Ok(None), |v| Ok(Some(v)))
}

/// Local tox public key hex when tox interop is enabled and running.
///
/// # Errors
/// Returns an error if the tox service key cannot be read.
#[cfg(not(feature = "tox"))]
pub const fn get_tox_public_key() -> Result<Option<String>, String> {
    Ok(None)
}
