//! External-transport interop API (storage/mapping; tox send is feature-gated).

use crate::interop::{self, ExternalTransport, InboundMessage};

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
) -> Result<Vec<crate::generated::models_queryable::ExternalMessageRow>, String> {
    let transport = parse_transport(transport)?;
    interop::store::list_external_messages(transport, external_id)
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
