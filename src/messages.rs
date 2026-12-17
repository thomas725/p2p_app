//! Message persistence and retrieval functions

use crate::{
    generated::models_insertable::NewMessage, generated::models_queryable::Message,
    generated::schema::messages::dsl::messages,
};
use color_eyre::eyre::Context;
use diesel::{
    ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl as _, SelectableHelper as _,
};

/// Optional metadata for message creation
#[derive(Default)]
pub struct MessageMeta {
    /// Optional nickname of the message sender
    pub sender_nickname: Option<String>,
    /// Optional unique identifier for the message
    pub msg_id: Option<String>,
    /// Optional timestamp of when the message was sent
    pub sent_at: Option<f64>,
    /// Optional attachment descriptor (files lane §12)
    pub attachment: Option<crate::files::MessageAttachment>,
    /// Immutable reply snapshot (US-006), stored as `reply_to_json`.
    pub reply_to: Option<crate::ReplyRef>,
    /// Whether the message body was end-to-end encrypted (US-042); persisted
    /// so the marker survives a reload.
    pub encrypted: bool,
}

/// Save a message to the database.
///
/// Inserts a new message with the given content and metadata.
/// Messages are marked as unsent initially; use `mark_message_sent()` after transmission.
///
/// # Arguments
/// * `content` - Message text (can be empty string)
/// * `peer_id` - Sender's peer ID (None for local user)
/// * `topic` - Topic for broadcast messages (e.g., [`crate::CHAT_TOPIC`])
/// * `is_direct` - True for direct peer-to-peer, false for broadcast
/// * `target_peer` - Recipient peer ID (required if `is_direct` is true)
///
/// # Returns
/// The inserted Message with auto-generated id and timestamps
///
/// # Errors
/// Returns an error if the message cannot be inserted into the database.
pub fn save_message(
    content: &str,
    peer_id: Option<&str>,
    topic: &str,
    is_direct: bool,
    target_peer: Option<&str>,
) -> color_eyre::Result<Message> {
    save_message_with_meta(
        content,
        peer_id,
        topic,
        is_direct,
        target_peer,
        MessageMeta::default(),
    )
}

/// Save a message with optional metadata.
///
/// Inserts a new message with the given content and optional metadata including
/// sender nickname, message ID, and send timestamp.
///
/// # Arguments
/// * `content` - Message text
/// * `peer_id` - Optional peer ID of the sender
/// * `topic` - Topic/channel where message was sent
/// * `is_direct` - Whether this is a direct message (true) or broadcast (false)
/// * `target_peer` - Optional recipient peer ID for direct messages
/// * `meta` - Optional metadata (nickname, message ID, timestamp)
///
/// # Returns
/// The saved message with database-assigned ID
///
/// # Errors
/// Returns an error if the message cannot be inserted into the database.
pub fn save_message_with_meta(
    content: &str,
    peer_id: Option<&str>,
    topic: &str,
    is_direct: bool,
    target_peer: Option<&str>,
    meta: MessageMeta,
) -> color_eyre::Result<Message> {
    let conn = &mut crate::sqlite_connect()?;
    let reply_to_json = meta.reply_to.as_ref().and_then(crate::reply::encode);
    let new_msg = NewMessage {
        content: content.to_string(),
        peer_id: peer_id.map(std::string::ToString::to_string),
        topic: topic.to_string(),
        sent: 0,
        is_direct: i32::from(is_direct),
        target_peer: target_peer.map(std::string::ToString::to_string),
        sender_nickname: meta.sender_nickname,
        msg_id: meta.msg_id,
        reply_to_json,
        sent_at: meta.sent_at,
        attachment_json: meta
            .attachment
            .as_ref()
            .and_then(crate::files::attachment_to_json),
        encrypted: i32::from(meta.encrypted),
    };
    diesel::insert_into(crate::generated::schema::messages::table)
        .values(&new_msg)
        .returning(Message::as_returning())
        .get_result(conn)
        .wrap_err_with(|| {
            format!(
                "Failed to save message: content='{content}', topic='{topic}', is_direct={is_direct}"
            )
        })
        .inspect(|msg| {
            #[cfg(feature = "tracing")]
            tracing::debug!(message_id = msg.id, "Message saved to database");
            #[cfg(not(feature = "tracing"))]
            let _ = msg;
        })
}

/// Mark a message as sent by ID.
///
/// # Errors
/// Returns an error if the database update fails.
pub fn mark_message_sent(id: i32) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    diesel::update(
        crate::generated::schema::messages::table
            .filter(crate::generated::schema::messages::id.eq(id)),
    )
    .set(crate::generated::schema::messages::sent.eq(1))
    .execute(conn)?;
    Ok(())
}

/// Locally hide a message we sent (US-005).
///
/// Only an outgoing (`sent = 1`) row that is not already a tombstone is
/// stamped with the current Unix timestamp; incoming rows are never deletable.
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

/// Load broadcast messages for a topic, newest first, limited to count.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn load_messages(topic: &str, limit: usize) -> color_eyre::Result<Vec<Message>> {
    let conn = &mut crate::sqlite_connect()?;
    let msgs = messages
        .filter(crate::generated::schema::messages::topic.eq(topic))
        .filter(crate::generated::schema::messages::is_direct.eq(0))
        .filter(crate::generated::schema::messages::deleted_at.is_null())
        .order_by(crate::generated::schema::messages::created_at.desc())
        .then_order_by(crate::generated::schema::messages::id.desc())
        .limit(crate::usize_limit_to_i64(limit))
        .select(Message::as_select())
        .load(conn)?;
    Ok(msgs)
}

/// Load the most recent direct messages with a peer, oldest first.
///
/// The cap applies to the *newest* rows: select DESC + `LIMIT`, then reverse so
/// callers still receive a chronological (oldest-first) transcript. Ordering
/// ASC before limiting would keep the oldest `limit` rows and silently drop the
/// end of an active conversation once it exceeds the cap.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn load_direct_messages(target_peer: &str, limit: usize) -> color_eyre::Result<Vec<Message>> {
    let conn = &mut crate::sqlite_connect()?;
    let mut msgs = messages
        .filter(crate::generated::schema::messages::target_peer.eq(target_peer))
        .filter(crate::generated::schema::messages::is_direct.eq(1))
        .filter(crate::generated::schema::messages::deleted_at.is_null())
        .order_by(crate::generated::schema::messages::created_at.desc())
        .then_order_by(crate::generated::schema::messages::id.desc())
        .limit(crate::usize_limit_to_i64(limit))
        .select(Message::as_select())
        .load(conn)?;
    msgs.reverse();
    Ok(msgs)
}

/// Load one device's received location track, optionally filtered by a
/// Rust-parsed time range.
///
/// Device-centric by construction: the query keys on the sending device's
/// `peer_id` only, never on a user/contact id, so two devices of one account
/// can never be mixed into a single track. `from`/`to` are user-facing filters
/// (`"24 hours ago"`, ISO dates, `"now"`, or empty for unbounded); Rust owns
/// their grammar via [`crate::location::parse_location_time_filter`].
///
/// As with [`load_direct_messages`], the cap applies to the *newest* rows:
/// select DESC + `LIMIT`, then sort by the sender's embedded timestamp. Ordering
/// ASC before limiting would keep the oldest DMs and silently drop recent
/// samples once one device exceeds the cap.
///
/// # Errors
/// Returns a validation error for a bad filter or a human-readable DB error.
pub fn load_location_track(
    peer_id: String,
    from_text: Option<String>,
    to_text: Option<String>,
) -> Result<Vec<crate::location::LocationTrackPoint>, String> {
    let now = crate::fmt::current_timestamp();
    let parse_bound = |text: Option<String>| -> Result<Option<f64>, String> {
        text.map_or(Ok(None), |text| match text.trim() {
            "" | "all" => Ok(None),
            value => crate::location::parse_location_time_filter(value, now).map(Some),
        })
    };
    let from = parse_bound(from_text)?;
    let to = parse_bound(to_text)?;

    let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
    let mut points: Vec<crate::location::LocationTrackPoint> = messages
        .filter(crate::generated::schema::messages::peer_id.eq(peer_id))
        .filter(crate::generated::schema::messages::is_direct.eq(1))
        .filter(crate::generated::schema::messages::sent.eq(0))
        .filter(crate::generated::schema::messages::deleted_at.is_null())
        .order_by(crate::generated::schema::messages::created_at.desc())
        .then_order_by(crate::generated::schema::messages::id.desc())
        .limit(crate::usize_limit_to_i64(crate::types::MAX_DM_HISTORY))
        .select(Message::as_select())
        .load(conn)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter_map(|row| crate::location::parse_location_message(&row.content))
        .filter(|point| {
            from.is_none_or(|bound| point.timestamp_secs >= bound)
                && to.is_none_or(|bound| point.timestamp_secs <= bound)
        })
        .collect();
    points.sort_by(|left, right| {
        left.timestamp_secs
            .total_cmp(&right.timestamp_secs)
            .then_with(|| left.sequence.cmp(&right.sequence))
    });
    Ok(points)
}

/// Save a message receipt (delivery/read confirmation).
///
/// Records when a message was delivered to or read by a peer.
/// Receipts track message acknowledgments and read status.
///
/// # Arguments
/// * `msg_id` - ID of the message being acknowledged
/// * `peer_id` - ID of the peer sending the receipt
/// * `kind` - Receipt type: `0` = broadcast ack, `1` = direct-message ack
///   (mirrors `i32::from(is_dm)` in the TUI command processor; a kind-0 receipt
///   is precisely the "peer acknowledged our broadcast" signal).
/// * `confirmed_at` - Timestamp when the receipt was confirmed
///
/// # Errors
/// Returns an error if the database insert fails.
mod receipts;
pub use receipts::{
    confirmed_message_ids, incoming_dm_exists, load_receipts, message_is_dm, save_receipt,
};

mod stats;
pub use stats::{
    PeerMessageStats, broadcast_unread_count, get_all_peer_stats, mark_broadcast_viewed,
};

#[cfg(test)]
#[path = "../tests/unit/unit_messages.rs"]
mod tests;
