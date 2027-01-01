//! Canonical chat transcript export.
//!
//! One Rust formatter for all three conversation scopes (broadcast, DM,
//! group): the line shape mirrors the on-screen transcript
//! (`{date} [{sender}] {body}`) and the body is hydrated exactly like a
//! reloaded row — attachment chip, local-edit marker and `[e2e]` prefix
//! included — so an exported file reads like the conversation it came from.
//! Frontends only pick the scope and save the returned text; no formatting
//! happens outside this module.
//!
//! Tombstoned rows are skipped (they are hidden on screen too), and the cap
//! applies to the newest rows, oldest-first in the output, matching the
//! history loaders.

use crate::generated::models_queryable::{GroupMessage, Message};

/// Render the stored body exactly like the transcript row it exports.
fn canonical_body(
    content: &str,
    attachment_json: Option<&str>,
    edited: bool,
    encrypted: bool,
) -> String {
    crate::e2e::mark_encrypted(
        crate::files::render_stored_display_body(content, attachment_json, edited),
        encrypted,
    )
}

/// Sender label for an export line.
///
/// The same identity rule as the search DTO (`mobile_api::message_sender_label`,
/// which is mobile-gated and therefore not reachable from this core module):
/// the nickname stored on the row wins, then "Me" for our own rows, then the
/// short peer-id tail, then "Unknown".
fn sender_label(sender_nickname: Option<&str>, peer_id: Option<&str>, sent: bool) -> String {
    if let Some(name) = sender_nickname.filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    if sent {
        return "Me".to_string();
    }
    peer_id.map_or_else(|| "Unknown".to_string(), crate::fmt::short_peer_id)
}

/// Export timestamp for a row: the send instant when the row carries one,
/// else its creation stamp, as `YYYY-MM-DD HH:MM` (local for epoch sends,
/// stored UTC for creation fallbacks).
fn line_timestamp(sent_at: Option<f64>, created_at: &chrono::NaiveDateTime) -> String {
    if let Some(epoch) = sent_at {
        let secs = num_traits::ToPrimitive::to_i64(&epoch.trunc()).unwrap_or_default();
        if let Some(instant) = chrono::DateTime::from_timestamp(secs, 0) {
            return instant
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string();
        }
    }
    created_at.format("%Y-%m-%d %H:%M").to_string()
}

/// One export line for a `messages` row (broadcast or DM).
fn message_row_line(row: &Message) -> String {
    format!(
        "{} [{}] {}",
        line_timestamp(row.sent_at, &row.created_at),
        sender_label(
            row.sender_nickname.as_deref(),
            row.peer_id.as_deref(),
            row.sent == 1,
        ),
        canonical_body(
            &row.content,
            row.attachment_json.as_deref(),
            row.edited_at.is_some(),
            row.encrypted == 1,
        ),
    )
}

/// One export line for a `group_messages` row.
fn group_row_line(row: &GroupMessage) -> String {
    format!(
        "{} [{}] {}",
        line_timestamp(row.sent_at, &row.created_at),
        sender_label(
            row.sender_nickname.as_deref(),
            row.peer_id.as_deref(),
            row.sent == 1,
        ),
        canonical_body(
            &row.content,
            row.attachment_json.as_deref(),
            row.edited_at.is_some(),
            false,
        ),
    )
}

/// Render one conversation's stored history as export text.
///
/// Exactly one scope is picked from the flat arguments (mirroring the search
/// facade): `group_id` wins, then `peer_id` (DM history), and both `None`
/// means the broadcast chat. `limit` clamps like the history loaders; a
/// zero/`usize::MAX` cap means every stored row.
///
/// # Errors
/// Returns an error if the underlying query fails.
pub fn chat_transcript_text(
    peer_id: Option<&str>,
    group_id: Option<&str>,
    limit: usize,
) -> color_eyre::Result<String> {
    if let Some(group_id) = group_id.filter(|id| !id.trim().is_empty()) {
        let rows = crate::groups::load_group_messages(group_id, limit)?;
        return Ok(rows
            .iter()
            .map(group_row_line)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    if let Some(peer) = peer_id.filter(|id| !id.trim().is_empty()) {
        let rows = crate::messages::load_direct_messages(peer, limit)?;
        return Ok(rows
            .iter()
            .map(message_row_line)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let rows = crate::messages::load_messages(crate::behavior::CHAT_TOPIC, limit)?;
    Ok(rows
        .iter()
        .rev()
        .map(message_row_line)
        .collect::<Vec<_>>()
        .join("\n"))
}
