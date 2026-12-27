//! Thin API facade for mobile hosts.
//!
//! Keep this module smaller and more stable than the internal Rust API. Flutter,
//! Android services, and future iOS bindings should depend on this facade rather
//! than reaching into TUI/desktop-oriented modules directly.

use crate::sort::SortableRow;
use chrono::TimeZone;
use serde::{Deserialize, Serialize};

/// Format an ISO timestamp string ("YYYY-MM-DD HH:MM:SS") to "HH:MM".
///
/// Used by Dart/Flutter UI to display message timestamps. Uses a checked
/// character slice so a string shorter than expected never panics.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn format_time_hhmm(dt: &str) -> String {
    match dt.get(11..16) {
        Some(hhmm) => hhmm.to_string(),
        None => dt.to_string(),
    }
}

/// Check if scroll position indicates at bottom
///
/// Returns true if the scroll offset is at or past the point where the bottom
/// of the content becomes visible given the visible area size.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
#[flutter_rust_bridge::frb(type_64bit_int)]
pub fn is_at_bottom(scroll_offset: usize, total: usize, visible: usize) -> bool {
    scroll_offset >= total.saturating_sub(visible)
}

/// Canonical name-origin classification for a peer's displayed name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MobileNameOrigin {
    pub label: String,
    pub detail: String,
}

/// Classify where a peer's displayed name came from (local > received > generated).
///
/// Mirrors TUI `nickname::name_origin` so web/native helpers share one rule.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn name_origin(
    local_nickname: Option<String>,
    received_nickname: Option<String>,
) -> MobileNameOrigin {
    let local_present = local_nickname.is_some();
    let received_present = received_nickname.is_some();
    let origin = crate::nickname::name_origin(local_present, received_present);
    MobileNameOrigin {
        label: origin.label.to_string(),
        detail: origin.detail.to_string(),
    }
}

/// Canonical quoted header for a reply snapshot (single-line, bounded).
///
/// Mirrors the TUI transcript so frontends do not re-implement preview rules.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn quoted_header(reply: crate::ReplyRef) -> String {
    crate::reply::quoted_header(&reply)
}

/// Canonical sender label for a message row or reply snapshot.
///
/// Prefers a known nickname, then `Me` for own rows, then the short peer-id
/// tail, then `Unknown`.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn message_sender_label(
    sender_nickname: Option<String>,
    peer_id: Option<String>,
    is_own: bool,
) -> String {
    if let Some(name) = sender_nickname {
        return name;
    }
    if is_own {
        return "Me".to_string();
    }
    if let Some(peer_id) = peer_id {
        return crate::fmt::short_peer_id(&peer_id);
    }
    "Unknown".to_string()
}

/// Canonical edited-marker label shown by chat UIs.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn edited_marker() -> String {
    crate::fmt::EDITED_MARKER_SUFFIX.trim_start().to_owned()
}

/// Parameters for [`format_clipboard_message`].
#[derive(Debug, Clone, Default)]
pub struct FormatClipboardMessageParams {
    pub sender_nickname: Option<String>,
    pub peer_id: Option<String>,
    pub is_own: bool,
    pub content: String,
    pub edited: bool,
    pub timestamp: String,
    pub reply: Option<crate::ReplyRef>,
    pub attachment_name: Option<String>,
    pub attachment_size: Option<u64>,
}

/// Format one copied message block for the clipboard.
///
/// Centralizes the sender/quote/body/edited/timestamp composition that Flutter
/// used to build inline, so frontends share the same rule. The body includes
/// the canonical attachment chip when present (matching TUI transcript copy).
/// The returned block has no trailing blank separator line; callers join
/// multiple blocks.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn format_clipboard_message(params: FormatClipboardMessageParams) -> String {
    let sender = message_sender_label(params.sender_nickname, params.peer_id, params.is_own);
    let attachment = params
        .attachment_name
        .map(|name| crate::files::MessageAttachment {
            file_id: String::new(),
            name,
            size: params.attachment_size.unwrap_or(0),
            mime: None,
        });
    let body = crate::files::render_message_body(&params.content, attachment.as_ref());
    let body = crate::fmt::with_edited_marker_if(params.edited, &body);
    let mut out = String::new();
    out.push_str(&sender);
    out.push('\n');
    if let Some(r) = params.reply {
        out.push_str(&quoted_header(r));
        out.push('\n');
    }
    out.push_str(&body);
    out.push('\n');
    out.push_str(&params.timestamp);
    out
}

/// Join log lines for clipboard/export using the same rule as the TUI
/// "Copy All" action. Returns `None` for an empty buffer.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn format_logs_for_copy(logs: Vec<String>) -> Option<String> {
    crate::clipboard::copy_all_logs(&logs)
}

/// Freeze a Flutter chat row into the immutable reply snapshot sent on the wire.
///
/// Dart used to assemble this itself, duplicating the sender-label, attachment
/// body and bounded-preview rules. This pure helper is the single source for
/// both FRB and the web client, so a quote captured in any chat surface follows
/// the same canonical rules as the TUI's `reply::from_display_line`.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn reply_draft(
    msg_id: Option<String>,
    sender_nickname: Option<String>,
    peer_id: Option<String>,
    content: String,
    attachment: Option<crate::mobile_node::MobileAttachment>,
) -> Option<crate::ReplyRef> {
    let msg_id = msg_id.filter(|id| !id.trim().is_empty())?;
    let sender = reply_sender_label(sender_nickname.as_deref(), peer_id.as_deref());
    let attachment = attachment.map(crate::files::MessageAttachment::from);
    let body = crate::files::render_message_body(&content, attachment.as_ref());
    Some(crate::ReplyRef::new(msg_id, sender, &body))
}

/// Sender tag frozen into a draft: the resolved nickname first, then the short
/// peer ID (the last 8 characters, matching [`crate::fmt::short_peer_id`] and
/// the TUI transcript tag), with `Me` only as a last resort for rows we sent
/// ourselves.
fn reply_sender_label(sender_nickname: Option<&str>, peer_id: Option<&str>) -> String {
    sender_nickname.map_or_else(
        || peer_id.map_or_else(|| "Me".to_string(), crate::fmt::short_peer_id),
        str::to_string,
    )
}

/// A known peer joined with its message counts, fetched in a single call.
///
/// Flutter populates both the peer list and the peer table's count columns
/// from this one response, avoiding the N+1 round trip over
/// [`crate::messages::get_all_peer_stats`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerWithStats {
    /// Stable peer ID of the device.
    pub peer_id: String,
    /// Resolved display name (local → received → generated petname).
    pub display_name: String,
    /// First contact, formatted for display.
    pub first_seen: String,
    /// Last activity, formatted for display.
    pub last_seen: String,
    /// Nickname received from the peer, if any.
    pub nickname: Option<String>,
    /// Nickname assigned locally to this device, if any.
    pub local_nickname: Option<String>,
    /// Number of direct messages exchanged with this peer.
    pub dm_count: i64,
    /// Number of broadcasts sent to this peer (the "Broadcast" column).
    pub broadcast_sent_to_peer: i64,
}

/// Load all known peers and their message statistics in a single round trip.
///
/// Combines the peer list (`get_known_peers`) with per-peer stats via the
/// bulk [`crate::messages::get_all_peer_stats`] (one grouped query), mirroring
/// what Flutter's `_refreshPeers` does with N+1 calls, so the UI needs only
/// one FFI call regardless of peer count.
///
/// # Errors
/// Returns an error if the peers or their stats cannot be loaded.
pub fn get_peers_with_stats() -> Result<Vec<PeerWithStats>, String> {
    let peers = crate::mobile_node::get_known_peers()?;
    let stats = crate::messages::get_all_peer_stats().map_err(|e| e.to_string())?;
    let mut rows = Vec::with_capacity(peers.len());
    for p in peers {
        let stats = stats.get(&p.peer_id);
        rows.push(PeerWithStats {
            peer_id: p.peer_id,
            display_name: p.display_name,
            first_seen: p.first_seen,
            last_seen: p.last_seen,
            nickname: p.nickname,
            local_nickname: p.local_nickname,
            dm_count: stats.map_or(0, |s| s.dm_count),
            broadcast_sent_to_peer: stats.map_or(0, |s| s.broadcast_sent_to_peer),
        });
    }
    Ok(rows)
}

/// One device row inside a contact's roster entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileContactDevice {
    /// libp2p peer ID of this device.
    pub peer_id: String,
    /// Resolved display name of this device.
    pub display_name: String,
    /// First contact, formatted for display.
    pub first_seen: String,
    /// Last activity, formatted for display.
    pub last_seen: String,
    /// Nickname received from the device, if any.
    pub received_nickname: Option<String>,
    /// Nickname assigned locally to this device, if any.
    pub local_nickname: Option<String>,
}

/// One row of the Contacts tab, as exposed to Flutter.
///
/// A user's bound devices are collapsed into a single row
/// ([`MobileContactRow::device_rows`]); unbound peers appear as single-device
/// rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileContactRow {
    /// Stable key: `user_id` when [`MobileContactRow::is_user`], else `peer_id`.
    pub contact_id: String,
    /// True when this row represents a bound user (several devices).
    pub is_user: bool,
    /// Display name used for the contact row.
    pub display_name: String,
    /// Number of devices collapsed into this row.
    pub device_count: usize,
    /// The collapsed devices, expanded into sub-rows in the UI.
    pub device_rows: Vec<MobileContactDevice>,
    /// Earliest first-seen across the contact's devices, formatted.
    pub first_seen: String,
    /// Latest last-seen across the contact's devices, formatted.
    pub last_seen: String,
    /// Direct messages aggregated across all of the contact's devices.
    pub dm_count: i64,
    /// Broadcasts sent across all of the contact's devices.
    pub broadcast_sent_to_peer: i64,
}

fn contact_device_from(device: crate::contacts::ContactDevice) -> MobileContactDevice {
    MobileContactDevice {
        peer_id: device.peer_id,
        display_name: device.display_name,
        first_seen: device.first_seen,
        last_seen: device.last_seen,
        received_nickname: device.received_nickname,
        local_nickname: device.local_nickname,
    }
}

fn contact_row_from(row: crate::contacts::ContactRow) -> MobileContactRow {
    MobileContactRow {
        contact_id: row.contact_id,
        is_user: row.is_user,
        display_name: row.display_name,
        device_count: row.device_count,
        device_rows: row
            .device_rows
            .into_iter()
            .map(contact_device_from)
            .collect(),
        first_seen: row.first_seen,
        last_seen: row.last_seen,
        dm_count: row.dm_count,
        broadcast_sent_to_peer: row.broadcast_sent_to_peer,
    }
}

/// Load the canonical Contacts-tab roster in a single round trip.
///
/// Mirrors [`crate::contacts::load_contacts`] for Flutter: bound devices
/// collapse into user rows, unbound peers stay single-device rows, and stats
/// are aggregated per contact.
///
/// # Errors
/// Returns an error if the roster cannot be loaded.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_contacts_with_stats() -> Result<Vec<MobileContactRow>, String> {
    crate::contacts::load_contacts()
        .map(|rows| rows.into_iter().map(contact_row_from).collect())
        .map_err(|e| e.to_string())
}

/// One contact row of the Contacts tab, as fed to [`sort_contacts`].
///
/// Flutter rebuilds this from `MobileContactRow`s; the sort only needs the
/// columns it orders on, so the FFI round trip stays small.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactSortInput {
    /// Stable key: `user_id` when the contact is a bound user, else `peer_id`.
    pub contact_id: String,
    /// Display name used by the name column.
    pub display_name: String,
    /// Last activity, parsed by the canonical `parse_last_seen_ms`.
    pub last_seen: String,
    /// First contact, parsed by the canonical `parse_last_seen_ms`.
    pub first_seen: String,
    /// Direct messages aggregated across the contact's devices.
    pub dm_count: i64,
    /// Broadcasts sent across the contact's devices.
    pub broadcast_sent_to_peer: i64,
}

#[flutter_rust_bridge::frb(ignore)]
impl SortableRow for ContactSortInput {
    fn display_name(&self) -> &str {
        &self.display_name
    }

    fn stable_id(&self) -> &str {
        &self.contact_id
    }

    fn last_seen(&self) -> &str {
        &self.last_seen
    }

    fn first_seen(&self) -> &str {
        &self.first_seen
    }

    fn dm_count(&self) -> i64 {
        self.dm_count
    }

    fn broadcasts_sent(&self) -> i64 {
        self.broadcast_sent_to_peer
    }
}

/// Sort a Contacts-tab roster by the given column and order, mirroring the
/// canonical `contacts::sort_canonical_rows` used by the TUI and the DB
/// loader: column `0` name, `1` DM count, `2` broadcast count, `3` last seen,
/// `4` first seen (any other value falls back to name). Every column ties on
/// the contact's stable key (`contact_id`), so the result is total and
/// deterministic; a descending sort reverses the WHOLE ordering (tie-break
/// included — Rust `ord.reverse()`). Seen columns use the canonical
/// [`crate::fmt::parse_last_seen_ms`] (0 on unparseable input).
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn sort_contacts(
    contacts: Vec<ContactSortInput>,
    sort_column: u32,
    ascending: bool,
) -> Vec<ContactSortInput> {
    crate::sort::sort_rows_by_column(contacts, sort_column, ascending)
}

/// Sort a list of peer IDs in the canonical ASCII order the TUI's Settings
/// rows use (lexicographic, which is what `str::sort` gives for ASCII ids).
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn sort_peer_ids(peer_ids: Vec<String>) -> Vec<String> {
    crate::sort::sort_peer_ids(peer_ids)
}

/// Dedupe and sort peer IDs in canonical ASCII lexicographic order.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn canonical_peer_ids(peer_ids: Vec<String>) -> Vec<String> {
    crate::sort::canonical_peer_ids(peer_ids)
}

/// Pick the preferred connected peer when still present, otherwise the first
/// connected peer in canonical order. Returns `None` when no peers are connected.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn select_connected_peer(peer_ids: Vec<String>, preferred: Option<String>) -> Option<String> {
    let sorted = crate::sort::canonical_peer_ids(peer_ids);
    crate::connected::select_preferred_peer(&sorted, preferred.as_deref()).map(str::to_owned)
}

/// Relay circuit listen addresses from a snapshot's listen list, using the
/// same rule as the TUI Settings pane.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn circuit_listen_addrs(listen_addrs: Vec<String>) -> Vec<String> {
    crate::net_diag::circuit_listen_addrs(&listen_addrs)
}

#[flutter_rust_bridge::frb(ignore)]
impl crate::sort::BoundDeviceRow for MobileDeviceInfo {
    fn peer_id(&self) -> &str {
        &self.peer_id
    }

    fn bound_at(&self) -> &str {
        &self.bound_at
    }
}

/// Sort bound devices the way the TUI does: peer ID first, then `bound_at`
/// as a stable tie-break. Both keys are compared as strings (peer IDs are
/// ASCII and `bound_at` is a canonical `%Y-%m-%d %H:%M:%S` timestamp, so
/// lexicographic order matches chronological order).
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn sort_devices(devices: Vec<MobileDeviceInfo>) -> Vec<MobileDeviceInfo> {
    crate::sort::sort_bound_devices(devices)
}

/// One contact's searchable identity, as exposed to Flutter for filtering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactFilterInput {
    /// Stable contact (user) id.
    pub contact_id: String,
    /// Display name of the contact.
    pub contact_display_name: String,
    /// Peer IDs of the bound devices.
    pub device_peer_ids: Vec<String>,
    /// Display names of the bound devices.
    pub device_display_names: Vec<String>,
}

/// Filter a Contacts-tab roster by a (case-insensitive) substring query.
///
/// Uses the canonical `contacts::contact_matches_fields` rule so TUI and
/// mobile/web filtering cannot drift. An empty/whitespace query returns every
/// row unchanged.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn filter_contacts(
    contacts: Vec<ContactFilterInput>,
    query: String,
) -> Vec<ContactFilterInput> {
    let needle = query.trim();
    if needle.is_empty() {
        return contacts;
    }
    contacts
        .into_iter()
        .filter(|c| {
            crate::contacts::contact_matches_fields(
                needle,
                &c.contact_id,
                &c.contact_display_name,
                c.device_peer_ids.iter().map(String::as_str),
                c.device_display_names.iter().map(String::as_str),
            )
        })
        .collect()
}

/// A device bound into a user's device-set, as exposed to Flutter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileDeviceInfo {
    /// Unique identifier of the signed device→user claim
    pub claim_id: String,
    /// User this device is bound into
    pub user_id: String,
    /// Peer ID of the bound device
    pub peer_id: String,
    /// Canonical display name of the bound device (Rust-owned, like the TUI)
    pub display_name: String,
    /// Device pubkey (install key) being bound
    pub device_pubkey: Vec<u8>,
    /// Timestamp when the claim was bound, formatted for display
    pub bound_at: String,
}

fn device_info_from(
    binding: crate::generated::models_queryable::DeviceBinding,
) -> MobileDeviceInfo {
    // Resolve before moving `peer_id` into the DTO. The canonical lookup covers
    // the local device too, which never appears in the contact roster Dart
    // could otherwise search.
    let display_name = crate::nickname::get_peer_display_name_or_short(&binding.peer_id);
    MobileDeviceInfo {
        claim_id: binding.claim_id,
        user_id: binding.user_id,
        peer_id: binding.peer_id,
        display_name,
        device_pubkey: binding.device_pubkey,
        bound_at: chrono::Utc
            .from_utc_datetime(&binding.bound_at)
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
    }
}

/// Resolve this install's user ID from its stored identity and binding.
///
/// A user is "this install's user" when a live
/// [`crate::generated::models_queryable::DeviceBinding`] row binds our local
/// peer ID into that user's device-set. Returns `None`
/// before the install has been bound to any user.
///
/// # Errors
/// Returns an error if the local peer ID cannot be resolved or the DB lookup
/// fails.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_my_user_id() -> Result<Option<String>, String> {
    let local_peer = crate::get_local_peer_id().map_err(|e| e.to_string())?;
    crate::identity::find_user_id_for_peer(&local_peer.to_string()).map_err(|e| e.to_string())
}

/// List the live devices bound to a user, most recent first.
///
/// # Errors
/// Returns an error if the DB query fails.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_user_devices(user_id: String) -> Result<Vec<MobileDeviceInfo>, String> {
    crate::identity::list_user_devices(&user_id)
        .map(|devices| devices.into_iter().map(device_info_from).collect())
        .map_err(|e| e.to_string())
}

/// Result of opening/initializing the mobile database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileInitStatus {
    /// Effective database URL (may be a lock-diverted variant).
    pub database_url: String,
    /// This install's libp2p peer ID.
    pub local_peer_id: String,
}

/// Current mobile install identity reported to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobilePeerStatus {
    /// Effective database URL.
    pub database_url: String,
    /// This install's libp2p peer ID.
    pub local_peer_id: String,
    /// Our own nickname as announced to other users, if set.
    pub self_nickname: Option<String>,
}

/// Open (and migrate) the database at `db_path`, then report the local peer ID.
///
/// # Errors
/// Returns an error if the database or the local identity cannot be loaded.
#[flutter_rust_bridge::frb(ignore)]
pub fn init_mobile_database(db_path: String) -> Result<MobileInitStatus, String> {
    crate::db::set_db_url(&db_path);
    crate::init_database().map_err(|e| e.to_string())?;
    let local_peer_id = crate::get_local_peer_id().map_err(|e| e.to_string())?;

    Ok(MobileInitStatus {
        database_url: crate::get_database_url(),
        local_peer_id: local_peer_id.to_string(),
    })
}

/// Report the effective database URL, local peer ID, and our own nickname.
///
/// # Errors
/// Returns an error if the local identity or nickname cannot be read.
#[flutter_rust_bridge::frb(ignore)]
pub fn get_mobile_peer_status() -> Result<MobilePeerStatus, String> {
    let local_peer_id = crate::get_local_peer_id().map_err(|e| e.to_string())?;
    let self_nickname = crate::get_self_nickname().map_err(|e| e.to_string())?;

    Ok(MobilePeerStatus {
        database_url: crate::get_database_url(),
        local_peer_id: local_peer_id.to_string(),
        self_nickname,
    })
}

/// Number of cached public-DHT routing hints stored locally.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn get_dht_routing_cache_count() -> u32 {
    let count = crate::db::sqlite_connect()
        .ok()
        .and_then(|mut conn| crate::dht_routing_cache::count_u32(&mut conn));
    if let Some(value) = count {
        crate::net_diag::record_dht_routing_cache_hints(value);
        return value;
    }
    0
}

/// Live network diagnostics (interfaces, reachability, relay + DHT state).
///
/// Delegates to the single authoritative snapshot in [`crate::net_diag`], which
/// the swarm event loop keeps current; both frontends render the same values.
#[flutter_rust_bridge::frb(ignore)]
#[must_use]
pub fn get_network_details() -> crate::net_diag::NetworkDetails {
    crate::net_diag::snapshot()
}

/// Live ping-based connection quality for one peer (round-trip time, ping
/// successes/failures, loss fraction) with the canonical display labels.
///
/// Zeroed with `n/a` labels when the peer is not connected or no ping has
/// completed yet; the swarm event loop keeps the sample current.
#[flutter_rust_bridge::frb(ignore)]
#[must_use]
pub fn get_peer_quality(peer_id: &str) -> crate::net_diag::PeerQuality {
    crate::net_diag::peer_quality(peer_id)
}

/// The most recent connection to report when no peer is currently connected.
///
/// This session's last disconnection wins; after a restart we fall back to the
/// known peer with the newest `last_seen`, matching the TUI's Settings row.
/// Both the label and the timestamp are resolved here so Dart never formats a
/// clock or regenerates a petname — the web transport serializes the same
/// struct. DB errors degrade to `None` rather than failing the view.
#[flutter_rust_bridge::frb(ignore)]
#[must_use]
pub fn get_last_connection() -> Option<crate::connected::LastConnection> {
    if let Some((peer_id, at)) = crate::mobile_node::last_disconnection() {
        return Some(crate::connected::LastConnection::from_epoch(&peer_id, at));
    }
    crate::peers::load_peers()
        .ok()
        .and_then(|peers| peers.into_iter().max_by_key(|p| p.last_seen))
        .map(|peer| {
            crate::connected::LastConnection::new(
                &peer.peer_id,
                crate::fmt::format_peer_datetime(peer.last_seen),
            )
        })
}

/// The gossipsub network topic shared by all frontends.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn chat_topic() -> String {
    crate::api::chat_topic()
}

/// Parse a location-sharing interval string the way the TUI does: trim and
/// parse as `i64`; an unparseable value becomes `-1` so Rust's validator
/// rejects it with the same message a TUI user sees. Rust owns the grammar so
/// the two frontends cannot drift on what counts as a number.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn parse_location_interval(text: &str) -> i64 {
    text.trim().parse::<i64>().unwrap_or(-1)
}

/// Canonical quote preview: collapse whitespace and bound to 80 chars.
/// Mirrors Rust `reply::preview_line`; exposed so Flutter's quoted-header
/// fallback cannot drift from the TUI/web transcript.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn preview_line(value: &str) -> String {
    crate::reply::preview_line(value)
}

/// Canonical short-id tail (last `max` chars, or the whole id when shorter).
/// Mirrors Rust `fmt::short_id_tail`; exposed so Flutter's `shortIdTail`
/// helper cannot drift from the TUI's compact id labels.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn short_id_tail(id: &str, max: usize) -> String {
    crate::fmt::short_id_tail(id, max)
}

#[cfg(test)]
#[path = "../tests/unit/unit_mobile_api.rs"]
mod tests;
