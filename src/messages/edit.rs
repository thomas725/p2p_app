//! Edit/delete helpers for stored messages.

use diesel::{ExpressionMethods as _, OptionalExtension as _, QueryDsl as _, RunQueryDsl as _};

/// Returns `true` iff a row actually changed. This is local-only: no wire
/// message is sent and peers keep their own copy of the row.
///
/// # Errors
/// Returns an error string when the database write fails.
pub fn mark_message_deleted(id: i32) -> Result<bool, String> {
    use crate::generated::schema::messages as messages_table;
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let changed = diesel::update(
        messages_table::table
            .filter(messages_table::id.eq(id))
            .filter(messages_table::sent.eq(1))
            .filter(messages_table::deleted_at.is_null()),
    )
    .set(messages_table::deleted_at.eq(crate::fmt::current_timestamp()))
    .execute(conn)
    .map_err(|e| format!("failed to delete message {id}: {e}"))?;
    Ok(changed > 0)
}

/// Locally edit the body of a message we sent (US-005).
///
/// Only an outgoing (`sent = 1`), non-tombstoned row is changed; incoming rows
/// are never editable. The new body replaces the stored one and `edited_at`
/// records the LOCAL edit time, so both the content and the marker survive a
/// reload. Repeat edits are allowed and refresh the timestamp. Nothing leaves
/// this device: peers keep their original copy. Returns `true` iff a row changed.
///
/// # Errors
/// Returns an error string when the database write fails.
pub fn edit_message(id: i32, content: &str) -> Result<bool, String> {
    use crate::generated::schema::messages as messages_table;
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let changed = diesel::update(
        messages_table::table
            .filter(messages_table::id.eq(id))
            .filter(messages_table::sent.eq(1))
            .filter(messages_table::deleted_at.is_null()),
    )
    .set((
        messages_table::content.eq(content),
        messages_table::edited_at.eq(crate::fmt::current_timestamp()),
    ))
    .execute(conn)
    .map_err(|e| format!("failed to edit message {id}: {e}"))?;
    Ok(changed > 0)
}

/// Raw stored body of an editable sent row, for the TUI edit pre-fill.
///
/// The transcript line contains display-only decorations (timestamp, sender,
/// quote header, file chip, edit marker), so the editor must start from the
/// persisted `content` instead. `None` means the row is missing, incoming, or
/// tombstoned and therefore not editable.
///
/// # Errors
/// Returns an error string when the database read fails.
pub fn message_body(id: i32) -> Result<Option<String>, String> {
    use crate::generated::schema::messages as messages_table;
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    messages_table::table
        .filter(messages_table::id.eq(id))
        .filter(messages_table::sent.eq(1))
        .filter(messages_table::deleted_at.is_null())
        .select(messages_table::content)
        .first::<String>(conn)
        .optional()
        .map_err(|e| format!("failed to read message {id}: {e}"))
}

/// Fully rendered body of an edited sent row (attachment chip + edit marker).
///
/// Used after an edit so the in-memory transcript agrees with the next reload:
/// the chip is regenerated from `attachment_json` exactly once and the marker
/// comes from the persisted `edited_at`, never from the editor's text.
///
/// # Errors
/// Returns an error string when the database read fails.
pub fn message_display_body(id: i32) -> Result<Option<String>, String> {
    use crate::generated::schema::messages as messages_table;
    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let row = messages_table::table
        .filter(messages_table::id.eq(id))
        .filter(messages_table::sent.eq(1))
        .filter(messages_table::deleted_at.is_null())
        .select((
            messages_table::content,
            messages_table::attachment_json,
            messages_table::edited_at,
            messages_table::encrypted,
        ))
        .first::<(String, Option<String>, Option<f64>, i32)>(conn)
        .optional()
        .map_err(|e| format!("failed to read message {id}: {e}"))?;
    Ok(row.map(|(content, attachment_json, edited_at, encrypted)| {
        let body = crate::files::render_stored_display_body(
            &content,
            attachment_json.as_deref(),
            edited_at.is_some(),
        );
        // Keep the live sealed-DM marker on an in-place edit too, so the row
        // still matches the next DB reload.
        crate::e2e::mark_encrypted(body, encrypted != 0)
    }))
}
