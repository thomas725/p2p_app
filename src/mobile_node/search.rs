//! Message-history search facade shared by the FRB and web surfaces.
//!
//! The SQL lives in the canonical stores ([`crate::messages::search_chat_rows`]
//! and [`crate::groups::search_group_messages`]); this module only picks the
//! scope from the flat FRB/web arguments and maps rows onto
//! [`ChatSearchResult`], reusing the canonical chat formatting helpers so a
//! search hit renders exactly like the transcript row it points at.

use super::ChatSearchResult;
use crate::generated::models_queryable::{GroupMessage, Message};

/// Search one conversation's stored history.
///
/// Exactly one scope is picked from the flat arguments: `group_id` wins (group
/// history), then `peer_id` (DM history), and both `None` means the broadcast
/// chat. A blank/whitespace query returns no rows (the core refuses to match
/// everything), and `limit` clamps like the history loaders: a negative or
/// wrapping value means "every match".
///
/// # Errors
/// Returns an error if the underlying query fails.
#[flutter_rust_bridge::frb(ignore)]
pub fn search_chat_messages(
    peer_id: Option<String>,
    group_id: Option<String>,
    query: String,
    limit: i64,
) -> Result<Vec<ChatSearchResult>, String> {
    let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
    if let Some(group_id) = group_id.filter(|id| !id.trim().is_empty()) {
        let rows = crate::groups::search_group_messages(&group_id, &query, limit_usize)
            .map_err(|e| e.to_string())?;
        return Ok(rows.into_iter().map(group_row_to_result).collect());
    }
    let dm_peer = peer_id.filter(|id| !id.trim().is_empty());
    let scope = match dm_peer {
        Some(ref peer) => crate::messages::ChatSearchScope::Direct(peer),
        None => crate::messages::ChatSearchScope::Broadcast,
    };
    let rows =
        crate::messages::search_chat_rows(scope, &query, limit_usize).map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(message_row_to_result).collect())
}

/// Map one `messages` row (broadcast or DM hit) onto the shared result DTO.
fn message_row_to_result(row: Message) -> ChatSearchResult {
    let sent = row.sent == 1;
    let (sent_at, created_at) = super::chat::message_timestamps(row.sent_at, &row.created_at);
    let snippet = crate::e2e::mark_encrypted(
        crate::files::render_stored_display_body(
            &row.content,
            row.attachment_json.as_deref(),
            row.edited_at.is_some(),
        ),
        row.encrypted == 1,
    );
    ChatSearchResult {
        message_id: row.id,
        is_group: false,
        group_id: None,
        peer_id: row.peer_id.clone(),
        sender_label: crate::mobile_api::message_sender_label(
            row.sender_nickname,
            row.peer_id,
            sent,
        ),
        snippet,
        timestamp: sent_at.unwrap_or(created_at),
        sent,
    }
}

/// Map one `group_messages` row onto the shared result DTO.
fn group_row_to_result(row: GroupMessage) -> ChatSearchResult {
    let sent = row.sent == 1;
    let (sent_at, created_at) = super::chat::message_timestamps(row.sent_at, &row.created_at);
    ChatSearchResult {
        message_id: row.id,
        is_group: true,
        group_id: Some(row.group_id),
        peer_id: row.peer_id.clone(),
        sender_label: crate::mobile_api::message_sender_label(
            row.sender_nickname,
            row.peer_id,
            sent,
        ),
        snippet: crate::files::render_stored_display_body(
            &row.content,
            row.attachment_json.as_deref(),
            row.edited_at.is_some(),
        ),
        timestamp: sent_at.unwrap_or(created_at),
        sent,
    }
}
