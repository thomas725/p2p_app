//! Per-peer message statistics and broadcast unread tracking.

use crate::generated::schema::messages::dsl::messages;
use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl as _};
use std::collections::HashMap;

/// Per-peer message statistics shown in the peer-list table.
#[derive(Debug, Clone)]
pub struct PeerMessageStats {
    /// Direct messages exchanged with this peer (sent + received).
    pub dm_count: i64,
    /// Broadcast messages we sent that this peer was a recipient of.
    pub broadcast_sent_to_peer: i64,
}

/// One grouped row from [`get_all_peer_stats`]: the DM count for a single
/// peer, produced by a single `GROUP BY` query over `messages`.
#[derive(Debug, Clone, PartialEq, Eq, diesel::QueryableByName)]
struct PeerMessageAggregate {
    #[diesel(sql_type = diesel::sql_types::Text)]
    peer_id: String,
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    dm_count: i64,
}

/// Compute message statistics for **all** peers in two grouped queries.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_all_peer_stats() -> color_eyre::eyre::Result<HashMap<String, PeerMessageStats>> {
    use crate::generated::schema::broadcast_recipients::dsl as br;
    use diesel::{dsl::count, sql_query};
    let conn = &mut crate::sqlite_connect()?;

    let dm_sql = "
        SELECT peer_id, COALESCE(SUM(dm), 0) AS dm_count
        FROM (
            SELECT COALESCE(peer_id, target_peer) AS peer_id, 1 AS dm FROM messages
                WHERE is_direct = 1 AND deleted_at IS NULL
                  AND (peer_id IS NOT NULL OR target_peer IS NOT NULL)
        )
        GROUP BY peer_id";
    let dm_aggregates = sql_query(dm_sql).load::<PeerMessageAggregate>(conn)?;

    let recip_vec: Vec<(String, i64)> = br::broadcast_recipients
        .group_by(br::peer_id)
        .select((br::peer_id, count(br::peer_id)))
        .load::<(String, i64)>(conn)?;

    let mut result: HashMap<String, PeerMessageStats> = HashMap::with_capacity(dm_aggregates.len());
    for a in dm_aggregates {
        result.insert(
            a.peer_id,
            PeerMessageStats {
                dm_count: a.dm_count,
                broadcast_sent_to_peer: 0,
            },
        );
    }
    for (pid, count) in recip_vec {
        result
            .entry(pid)
            .or_insert_with(|| PeerMessageStats {
                dm_count: 0,
                broadcast_sent_to_peer: 0,
            })
            .broadcast_sent_to_peer = count;
    }

    Ok(result)
}

/// Number of non-deleted broadcast rows newer than the viewed watermark.
#[must_use]
pub fn broadcast_unread_count() -> usize {
    let Some(last_viewed_id) = crate::settings::broadcast_last_viewed_id() else {
        return 0;
    };
    let Ok(mut conn) = crate::sqlite_connect() else {
        return 0;
    };
    messages
        .filter(crate::generated::schema::messages::topic.eq(crate::CHAT_TOPIC))
        .filter(crate::generated::schema::messages::is_direct.eq(0))
        .filter(crate::generated::schema::messages::deleted_at.is_null())
        .filter(crate::generated::schema::messages::id.gt(last_viewed_id))
        .count()
        .get_result::<i64>(&mut conn)
        .ok()
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or_default()
}

/// Advance the viewed watermark to the newest broadcast row currently stored.
///
/// # Errors
/// Returns an error if the history query or the settings write fails.
pub fn mark_broadcast_viewed() -> Result<(), String> {
    let latest_id = {
        let conn = &mut crate::sqlite_connect().map_err(|e| e.to_string())?;
        messages
            .filter(crate::generated::schema::messages::topic.eq(crate::CHAT_TOPIC))
            .filter(crate::generated::schema::messages::is_direct.eq(0))
            .filter(crate::generated::schema::messages::deleted_at.is_null())
            .select(diesel::dsl::max(crate::generated::schema::messages::id))
            .first::<Option<i32>>(conn)
            .map_err(|e| format!("failed to read broadcast history: {e}"))?
            .unwrap_or_default()
    };
    if crate::settings::broadcast_last_viewed_id() == Some(latest_id) {
        return Ok(());
    }
    crate::settings::set_broadcast_last_viewed_id(latest_id)
}
