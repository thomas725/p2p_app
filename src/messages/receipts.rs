//! Message receipt persistence and delivery-confirmation lookups.

use crate::generated::models_insertable::NewMessageReceipt;
use color_eyre::eyre::Context;
use diesel::{BoolExpressionMethods, ExpressionMethods, QueryDsl, RunQueryDsl as _};

/// Broadcast delivery ack (back-fills `broadcast_recipients.confirmed_at`).
pub const RECEIPT_KIND_DELIVERY_BROADCAST: i32 = 0;
/// DM delivery ack (the "ok" response the receiver sends per inbound DM).
pub const RECEIPT_KIND_DELIVERY_DM: i32 = 1;
/// Read receipt ("seen"): the recipient viewed the message. Opt-in — only
/// sent when the reader enabled read receipts in Settings.
pub const RECEIPT_KIND_SEEN: i32 = 2;
/// Group delivery ack: one member persisted that group message.
pub const RECEIPT_KIND_DELIVERY_GROUP: i32 = 3;
/// Group read receipt ("seen", opt-in) for one group message.
pub const RECEIPT_KIND_SEEN_GROUP: i32 = 4;

/// Whether a receipt kind represents a read/seen acknowledgment.
#[must_use]
pub const fn is_seen_receipt_kind(kind: i32) -> bool {
    matches!(kind, RECEIPT_KIND_SEEN | RECEIPT_KIND_SEEN_GROUP)
}

/// Save a delivery/read receipt (idempotent on msg/peer/kind).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn save_receipt(
    msg_id: &str,
    peer_id: &str,
    kind: i32,
    confirmed_at: f64,
) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    let receipt = NewMessageReceipt {
        msg_id: msg_id.to_string(),
        peer_id: peer_id.to_string(),
        kind,
        confirmed_at,
    };
    diesel::insert_into(crate::generated::schema::message_receipts::table)
        .values(&receipt)
        .on_conflict((
            crate::generated::schema::message_receipts::msg_id,
            crate::generated::schema::message_receipts::peer_id,
            crate::generated::schema::message_receipts::kind,
        ))
        .do_update()
        .set(crate::generated::schema::message_receipts::confirmed_at.eq(confirmed_at))
        .execute(conn)?;

    // A kind-0 (delivered/ack) receipt for a broadcast we sent confirms that the
    // giver of the receipt received it — back-fill `broadcast_recipients.confirmed_at`
    // so we can attribute confirmed (not just transmitted) broadcasts to the peer.
    if kind == 0 {
        use crate::generated::schema::broadcast_recipients;
        diesel::update(
            crate::generated::schema::broadcast_recipients::table.filter(
                broadcast_recipients::msg_id
                    .eq(msg_id)
                    .and(broadcast_recipients::peer_id.eq(peer_id)),
            ),
        )
        .set(broadcast_recipients::confirmed_at.eq(confirmed_at))
        .execute(conn)?;
    }
    Ok(())
}

/// The subset of `msg_ids` that at least one recipient has acknowledged.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn confirmed_message_ids(
    msg_ids: &[String],
) -> color_eyre::Result<std::collections::HashSet<String>> {
    use crate::generated::schema::message_receipts;
    if msg_ids.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let conn = &mut crate::sqlite_connect()?;
    let ids: Vec<String> = message_receipts::table
        .filter(message_receipts::msg_id.eq_any(msg_ids))
        .select(message_receipts::msg_id)
        .distinct()
        .load(conn)
        .wrap_err("failed to load confirmed message ids")?;
    Ok(ids.into_iter().collect())
}

/// The subset of `msg_ids` a recipient has marked as read (DM kind 2 or
/// group kind 4).
///
/// # Errors
/// Returns an error if the database query fails.
pub fn seen_message_ids(
    msg_ids: &[String],
) -> color_eyre::Result<std::collections::HashSet<String>> {
    use crate::generated::schema::message_receipts;
    if msg_ids.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let conn = &mut crate::sqlite_connect()?;
    let ids: Vec<String> = message_receipts::table
        .filter(message_receipts::msg_id.eq_any(msg_ids))
        .filter(
            message_receipts::kind
                .eq(RECEIPT_KIND_SEEN)
                .or(message_receipts::kind.eq(RECEIPT_KIND_SEEN_GROUP)),
        )
        .select(message_receipts::msg_id)
        .distinct()
        .load(conn)
        .wrap_err("failed to load seen message ids")?;
    Ok(ids.into_iter().collect())
}

/// Resolve whether the message identified by `msg_id` is a direct message.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn message_is_dm(msg_id: &str) -> color_eyre::Result<Option<bool>> {
    use diesel::OptionalExtension as _;

    let conn = &mut crate::sqlite_connect()?;
    let is_direct = crate::generated::schema::messages::table
        .filter(crate::generated::schema::messages::msg_id.eq(msg_id))
        .filter(crate::generated::schema::messages::sent.eq(1))
        .select(crate::generated::schema::messages::is_direct)
        .first::<i32>(conn)
        .optional()?;
    Ok(is_direct.map(|d| d == 1))
}

/// Whether an incoming DM from `peer_id` with `msg_id` is already persisted.
#[must_use]
pub fn incoming_dm_exists(peer_id: &str, msg_id: &str) -> bool {
    use crate::generated::schema::messages as messages_table;
    let Ok(conn) = &mut crate::sqlite_connect() else {
        return false;
    };
    let count: i64 = messages_table::table
        .filter(messages_table::peer_id.eq(peer_id))
        .filter(messages_table::msg_id.eq(msg_id))
        .count()
        .get_result(conn)
        .unwrap_or(0);
    count > 0
}

/// Load all message receipts from the database.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn load_receipts()
-> color_eyre::eyre::Result<Vec<crate::generated::models_queryable::MessageReceipt>> {
    use crate::generated::models_queryable::MessageReceipt;
    use crate::generated::schema::message_receipts::dsl::message_receipts;
    use diesel::SelectableHelper;

    let conn = &mut crate::sqlite_connect()?;
    let receipts = message_receipts
        .select(MessageReceipt::as_select())
        .load(conn)?;
    Ok(receipts)
}
