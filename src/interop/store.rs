//! Persistence for external-transport contacts/messages and tox savedata.

use crate::generated::models_insertable::{
    NewExternalContact, NewExternalMessage, NewToxPendingMsgV3, NewToxSavedata,
};
use crate::generated::models_queryable::{
    ExternalContactRow, ExternalMessageRow, ToxPendingMsgV3Row, ToxSavedataRow,
};
use crate::generated::schema::{
    external_contacts, external_messages, tox_pending_msgv3, tox_savedata,
};
use crate::interop::{ExternalIdentity, ExternalTransport, InboundMessage};
use chrono::Utc;
use diesel::prelude::*;

/// Persist toxcore savedata (singleton row).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn save_tox_savedata(savedata: &[u8]) -> Result<(), String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let row = NewToxSavedata {
        id: 1,
        savedata: savedata.to_vec(),
        updated_at: Utc::now().to_rfc3339(),
    };
    diesel::insert_into(tox_savedata::table)
        .values(&row)
        .on_conflict(tox_savedata::id)
        .do_update()
        .set((
            tox_savedata::savedata.eq(&row.savedata),
            tox_savedata::updated_at.eq(&row.updated_at),
        ))
        .execute(conn)
        .map_err(|e| format!("failed to save tox savedata: {e}"))?;
    Ok(())
}

/// Load persisted toxcore savedata, if any.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn load_tox_savedata() -> Result<Option<Vec<u8>>, String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let row = tox_savedata::table
        .find(1)
        .select(ToxSavedataRow::as_select())
        .first::<ToxSavedataRow>(conn)
        .optional()
        .map_err(|e| format!("failed to load tox savedata: {e}"))?;
    Ok(row.map(|r| r.savedata))
}

/// Ensure an external contact exists (upsert by `transport+external_id`).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn upsert_external_contact(identity: &ExternalIdentity) -> Result<(), String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let row = NewExternalContact {
        transport: identity.transport.as_str().to_owned(),
        external_id: identity.external_id.clone(),
        display: identity.display.clone(),
        created_at: Utc::now().to_rfc3339(),
    };
    diesel::insert_into(external_contacts::table)
        .values(&row)
        .on_conflict((external_contacts::transport, external_contacts::external_id))
        .do_update()
        .set(external_contacts::display.eq(&row.display))
        .execute(conn)
        .map_err(|e| format!("failed to upsert external contact: {e}"))?;
    Ok(())
}

fn record_external_message(
    identity: &ExternalIdentity,
    direction: crate::interop::MessageDirection,
    body: &str,
) -> Result<i32, String> {
    upsert_external_contact(identity)?;
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let row = NewExternalMessage {
        transport: identity.transport.as_str().to_owned(),
        external_id: identity.external_id.clone(),
        direction: direction.as_str().to_owned(),
        body: body.to_owned(),
        sent_at: None,
        created_at: Utc::now().to_rfc3339(),
    };
    diesel::insert_into(external_messages::table)
        .values(&row)
        .execute(conn)
        .map_err(|e| format!("failed to record external message: {e}"))?;
    external_messages::table
        .select(external_messages::id)
        .order(external_messages::id.desc())
        .first::<i32>(conn)
        .map_err(|e| format!("failed to read external message id: {e}"))
}

/// Store an inbound external message and ensure its contact exists.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn record_inbound_external_message(msg: &InboundMessage) -> Result<i32, String> {
    record_external_message(
        &msg.from,
        crate::interop::MessageDirection::Inbound,
        &msg.body,
    )
}

/// Store an outbound external message and ensure its contact exists.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn record_outbound_external_message(to: &ExternalIdentity, body: &str) -> Result<i32, String> {
    record_external_message(to, crate::interop::MessageDirection::Outbound, body)
}

/// List messages for one external contact.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn list_external_messages(
    transport: ExternalTransport,
    external_id: &str,
) -> Result<Vec<ExternalMessageRow>, String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    external_messages::table
        .filter(external_messages::transport.eq(transport.as_str()))
        .filter(external_messages::external_id.eq(external_id))
        .order(external_messages::id.asc())
        .select(ExternalMessageRow::as_select())
        .load::<ExternalMessageRow>(conn)
        .map_err(|e| format!("failed to list external messages: {e}"))
}

/// List known external contacts for a transport.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn list_external_contacts(
    transport: ExternalTransport,
) -> Result<Vec<ExternalContactRow>, String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    external_contacts::table
        .filter(external_contacts::transport.eq(transport.as_str()))
        .order(external_contacts::id.asc())
        .select(ExternalContactRow::as_select())
        .load::<ExternalContactRow>(conn)
        .map_err(|e| format!("failed to list external contacts: {e}"))
}

/// Record a pending outgoing msg v3 message.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn upsert_tox_pending_msgv3(
    msg_id_hex: &str,
    friend_number: u32,
    body: &str,
) -> Result<(), String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let now = Utc::now().to_rfc3339();
    let friend_number_i32 =
        i32::try_from(friend_number).map_err(|_| "friend number out of range".to_owned())?;
    let row = NewToxPendingMsgV3 {
        msg_id_hex: msg_id_hex.to_owned(),
        friend_number: friend_number_i32,
        body: body.to_owned(),
        created_at: now.clone(),
        last_sent_at: Some(now),
        attempts: 1,
    };
    diesel::insert_into(tox_pending_msgv3::table)
        .values(&row)
        .on_conflict(tox_pending_msgv3::msg_id_hex)
        .do_update()
        .set((
            tox_pending_msgv3::body.eq(&row.body),
            tox_pending_msgv3::last_sent_at.eq(&row.last_sent_at),
            tox_pending_msgv3::attempts.eq(&row.attempts),
        ))
        .execute(conn)
        .map_err(|e| format!("failed to save pending msgv3: {e}"))?;
    Ok(())
}

/// List pending unacked msg v3 messages.
///
/// # Errors
/// Returns an error if the database read fails.
pub fn list_tox_pending_msgv3() -> Result<Vec<ToxPendingMsgV3Row>, String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    tox_pending_msgv3::table
        .order(tox_pending_msgv3::created_at.asc())
        .select(ToxPendingMsgV3Row::as_select())
        .load::<ToxPendingMsgV3Row>(conn)
        .map_err(|e| format!("failed to list pending msgv3: {e}"))
}

/// Mark a pending msg v3 as acked (delete it).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn ack_tox_pending_msgv3(msg_id_hex: &str) -> Result<bool, String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let n = diesel::delete(tox_pending_msgv3::table.find(msg_id_hex))
        .execute(conn)
        .map_err(|e| format!("failed to ack pending msgv3: {e}"))?;
    Ok(n > 0)
}

/// Record a resend attempt for a pending msg v3.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn touch_tox_pending_msgv3(msg_id_hex: &str) -> Result<(), String> {
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let now = Utc::now().to_rfc3339();
    let row = tox_pending_msgv3::table
        .find(msg_id_hex)
        .select(ToxPendingMsgV3Row::as_select())
        .first::<ToxPendingMsgV3Row>(conn)
        .optional()
        .map_err(|e| format!("failed to load pending msgv3: {e}"))?;
    if let Some(row) = row {
        diesel::update(tox_pending_msgv3::table.find(msg_id_hex))
            .set((
                tox_pending_msgv3::last_sent_at.eq(Some(now)),
                tox_pending_msgv3::attempts.eq(row.attempts.saturating_add(1)),
            ))
            .execute(conn)
            .map_err(|e| format!("failed to update pending msgv3: {e}"))?;
    }
    Ok(())
}
