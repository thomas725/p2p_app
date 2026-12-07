//! Canonical TUI transcript line formatting.
//!
//! The TUI renders every chat row as `{timestamp} [{sender}] {body}` (with an
//! optional quoted-reply header above it and an optional latency marker between
//! the timestamp and the sender). The same shape is produced by the broadcast,
//! DM and group paths — live events *and* database reloads — so the rules live
//! here instead of being copied into each formatter in `src/bin/tui`.
//!
//! The sender tag is the same identity rule used everywhere else: a row's
//! signed nickname wins, then the peer's display name (local nickname →
//! received nickname → short peer-id tail), then the caller-supplied own label
//! for a locally authored row.

use crate::types::StringMap;

/// Bracketed tag for a locally authored row: `[{own_label}]`.
///
/// `own_label` is usually our current nickname, but a DM transcript uses the
/// nickname that was sent to that peer, so it is passed in rather than looked
/// up here.
#[must_use]
pub fn own_tag(own_label: &str) -> String {
    format!("[{own_label}]")
}

/// Bracketed sender tag for one chat row.
///
/// * `sender_nickname` — the nickname stored on/by the row (may be empty but
///   `Some`); when present it wins outright, matching the TUI's historic
///   behaviour.
/// * `peer_id` — the signed sender; `None` marks our own row.
/// * `own_label` — our display label for an own row.
#[must_use]
pub fn sender_tag(
    sender_nickname: Option<&str>,
    peer_id: Option<&str>,
    local_nicknames: &StringMap<String>,
    received_nicknames: &StringMap<String>,
    own_label: &str,
) -> String {
    match (sender_nickname, peer_id) {
        (Some(nick), _) => own_tag(nick),
        (None, Some(pid)) => own_tag(&crate::fmt::peer_display_name(
            pid,
            local_nicknames,
            received_nicknames,
        )),
        (None, None) => own_tag(own_label),
    }
}

/// Assemble one transcript line.
///
/// `latency` is the already-formatted marker (`format_latency` output, e.g.
/// `12ms`) rendered before the sender tag; `None` leaves no gap. The optional
/// reply snapshot is placed above the line by the canonical quoted-header path.
#[must_use]
pub fn render(
    timestamp: &str,
    latency: Option<&str>,
    sender_tag: &str,
    body: &str,
    reply: Option<&crate::ReplyRef>,
) -> String {
    let latency = latency.map_or_else(String::new, |value| format!("{value} "));
    crate::reply::with_quoted_header(format!("{timestamp} {latency}{sender_tag} {body}"), reply)
}

#[cfg(test)]
#[path = "../tests/unit/unit_transcript.rs"]
mod tests;
