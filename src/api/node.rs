//! Node lifecycle and settings facade, split out of [`super`].
//!
//! Database init, peer/network status, persisted network peers, DHT/theme/
//! notification settings, node start/stop, logs, and event polling.
//! Re-exported through `crate::api` so FRB/web paths are unchanged.

use crate::mobile_api::{MobileInitStatus, MobilePeerStatus};
use crate::mobile_node::{MobilePeerRecord, SwarmEventJson};

/// Initialize the mobile database at the given path and return peer info.
///
/// # Errors
/// Returns an error if the database cannot be opened or initialized.
pub fn init_mobile_database(db_path: String) -> Result<MobileInitStatus, String> {
    crate::mobile_api::init_mobile_database(db_path)
}

/// Get current peer status (DB URL, peer ID, nickname).
///
/// # Errors
/// Returns an error if the status cannot be retrieved.
pub fn get_mobile_peer_status() -> Result<MobilePeerStatus, String> {
    crate::mobile_api::get_mobile_peer_status()
}

/// Live network diagnostics: interfaces (name/MAC/IPv4/IPv6), reachability,
/// relay reservations, and DHT connectivity/announcement state.
///
/// Both frontends poll this single snapshot; see [`crate::net_diag`].
#[must_use]
pub fn get_network_details() -> crate::net_diag::NetworkDetails {
    crate::mobile_api::get_network_details()
}

/// The gossipsub network topic shared by all frontends.
#[must_use]
pub fn chat_topic() -> String {
    crate::CHAT_TOPIC.to_string()
}

/// Resolve a peer display name using the Rust-owned nickname/petname/short-id
/// rule. Unknown peers are not persisted.
#[must_use]
pub fn peer_display_name_or_short(peer_id: &str) -> String {
    crate::nickname::get_peer_display_name_or_short(peer_id)
}

/// Number of cached public-DHT routing hints stored locally.
#[must_use]
pub fn get_dht_routing_cache_count() -> u32 {
    crate::mobile_api::get_dht_routing_cache_count()
}

/// Live ping-based connection quality for one peer (round-trip time, ping
/// successes/failures, loss fraction, canonical display labels).
///
/// Zeroed with `n/a` labels when the peer is not connected; both frontends
/// show the same Rust-formatted strings on the Peer Info page.
#[must_use]
pub fn get_peer_quality(peer_id: &str) -> crate::net_diag::PeerQuality {
    crate::mobile_api::get_peer_quality(peer_id)
}

/// The last connection to show when no peer is currently connected.
///
/// Rust resolves this session's last disconnect, or (after a restart) the
/// most recently seen known peer, including the display label and local
/// timestamp. Both frontends render the same struct.
#[must_use]
pub fn get_last_connection() -> Option<crate::connected::LastConnection> {
    crate::mobile_api::get_last_connection()
}

/// Persisted network peers (bootstrap + relay multiaddrs): the Settings-editable
/// replacement for the `P2P_BOOTSTRAP` / `P2P_RELAY` env vars.
///
/// Both frontends render the list; the node reads it once at start.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn list_network_peers() -> Result<Vec<crate::network_config::NetworkPeer>, String> {
    crate::network_config::list_network_peers().map_err(|e| e.to_string())
}

/// Add one persisted network peer (`kind` = `bootstrap` or `relay`).
///
/// The address is validated by parsing it back into a libp2p multiaddr; relay
/// entries must carry `/p2p/<peer-id>`. Adding an already-stored address is a
/// no-op that returns the existing row. Takes effect on the next node start.
///
/// # Errors
/// Returns a human-readable validation/persistence error.
pub fn add_network_peer(
    kind: &str,
    multiaddr: &str,
) -> Result<crate::network_config::NetworkPeer, String> {
    crate::network_config::add_network_peer(kind, multiaddr)
}

/// Remove the persisted network peer with `id`; true when a row was deleted.
///
/// # Errors
/// Returns an error if the database delete fails.
pub fn remove_network_peer(id: i32) -> Result<bool, String> {
    crate::network_config::remove_network_peer(id).map_err(|e| e.to_string())
}

/// Whether LAN-only mode is enabled (US-051).
///
/// LAN-only disables the DHT, relays and internet bootstrap; mDNS and direct
/// dials still work. Both frontends show this on Settings.
#[must_use]
pub fn get_lan_only() -> bool {
    crate::settings::lan_only()
}

/// Enable or disable LAN-only mode (US-051).
///
/// The change is persisted and applies on the **next node start** — the swarm's
/// discovery/relay wiring is fixed when the node is built.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_lan_only(enabled: bool) -> Result<(), String> {
    crate::settings::set_lan_only(enabled)
}

/// Whether read receipts (kind-2 "seen") are enabled. Off by default; both
/// frontends show this as the Settings privacy toggle.
#[must_use]
pub fn get_read_receipts() -> bool {
    crate::settings::read_receipts_enabled()
}

/// Enable or disable sending read receipts (Settings privacy toggle).
///
/// Applies immediately: the API layer consults the persisted flag before
/// queueing any "seen" receipt. Incoming receipts are recorded either way.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_read_receipts(enabled: bool) -> Result<(), String> {
    crate::settings::set_read_receipts_enabled(enabled)
}

/// DHT/discovery mode (`off`, `public`, or `private`).
#[must_use]
pub fn get_dht_mode() -> String {
    crate::settings::dht_mode().as_str().to_string()
}

/// Human-readable label for a DHT/discovery mode.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn dht_mode_label(mode: &str) -> String {
    crate::fmt::dht_mode_label(mode).to_owned()
}

/// Human-readable subtitle for a DHT/discovery mode.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn dht_mode_subtitle(mode: &str) -> String {
    crate::fmt::dht_mode_subtitle(mode).to_owned()
}

/// Persist the DHT/discovery mode (`off`, `public`, or `private`).
///
/// Persists the choice and, when the node is running, applies it to the live
/// swarm immediately (best-effort). If the node is not running, it takes
/// effect on the next start.
///
/// # Errors
/// Returns an error if the mode is invalid or the database write fails.
pub fn set_dht_mode(mode: &str) -> Result<(), String> {
    let mode =
        crate::settings::DhtMode::parse(mode).ok_or_else(|| format!("invalid DHT mode: {mode}"))?;
    crate::settings::set_dht_mode(mode)?;
    // Best-effort live apply; if the node is not running, the persisted value
    // takes effect on next start.
    let _ = crate::mobile_node::queue_swarm_command(crate::types::SwarmCommand::ApplyDhtMode);
    Ok(())
}

/// Public-DHT discovery choice as a stable frontend label.
///
/// Returns `"unset"`, `"enabled"`, or `"disabled"`; `unset` means the first-run
/// consent prompt is still pending. The value is read at node start only.
#[must_use]
pub fn get_public_dht_choice() -> String {
    crate::settings::public_dht_choice().as_str().to_owned()
}

/// Persist the public-DHT discovery choice.
///
/// The change applies on the **next node start** — the swarm's bootstrap and
/// address wiring is fixed when the node is built.
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_public_dht_enabled(enabled: bool) -> Result<(), String> {
    crate::settings::set_public_dht_enabled(enabled)
}

/// Explicit IP allow-list for public-DHT announcements.
///
/// An empty list means "any available" and is the default.
#[must_use]
pub fn get_public_dht_addresses() -> Vec<String> {
    crate::settings::public_dht_addresses()
}

/// Validate and persist the public-DHT address allow-list.
///
/// An empty list restores "any available". Applies on the **next node start**.
///
/// # Errors
/// Returns an error if an entry is not an IP address or the database write
/// fails.
pub fn set_public_dht_addresses(addresses: Vec<String>) -> Result<(), String> {
    crate::settings::set_public_dht_addresses(addresses)
}

/// Resolved theme snapshot for the active palette (US-025/US-026).
///
/// Carries the accent swatch list so a frontend renders exactly the options
/// Rust accepts — no colour values or valid names are duplicated in Dart.
#[must_use]
pub fn get_theme() -> crate::theme::AppTheme {
    crate::theme::current()
}

/// Persist the dark/light + accent theme choice (US-025/US-026).
///
/// The accent name is validated before any write; an unknown colour is an
/// error rather than a silently ignored value.
///
/// # Errors
/// Returns an error for an unknown accent name or a failed database write.
pub fn set_theme(dark: bool, accent_name: &str) -> Result<(), String> {
    crate::theme::set(dark, accent_name)
}

/// Current notification delivery channels (US-027/US-028).
#[must_use]
pub fn get_notification_settings() -> crate::notifications::NotificationSettings {
    crate::notifications::settings()
}

/// Persist the notification sound + desktop channels (US-027/US-028).
///
/// # Errors
/// Returns an error if the database write fails.
pub fn set_notification_settings(sound: bool, desktop: bool) -> Result<(), String> {
    crate::notifications::set_settings(sound, desktop)
}

/// Start the p2p node: init DB, build swarm, begin listening.
///
/// # Errors
/// Returns an error if the node fails to start.
pub fn start_node(db_path: String) -> Result<String, String> {
    crate::mobile_node::start_node(db_path)
}

/// Start the p2p node with automatic DB selection (lock-based, same as TUI).
/// Scans CWD for unlocked .db files, picks the first one, or creates a new one.
///
/// # Errors
/// Returns an error if the node fails to start.
pub fn start_node_auto() -> Result<String, String> {
    crate::mobile_node::start_node_auto()
}

/// Stop the p2p node.
///
/// # Errors
/// Returns an error if the node fails to stop.
pub fn stop_node() -> Result<(), String> {
    crate::mobile_node::stop_node()
}

/// Get all stored TUI log messages (for Log tab display).
#[must_use]
pub fn get_logs() -> Vec<String> {
    crate::logging::get_tui_logs()
}

/// Clear the in-memory TUI log buffer (Log tab "Clear" action).
pub fn clear_logs() {
    crate::logging::clear_tui_logs();
}

/// Poll the next swarm event (non-blocking).
///
/// # Errors
/// Returns an error if polling the swarm event fails.
pub fn poll_event() -> Result<Option<SwarmEventJson>, String> {
    crate::mobile_node::poll_event()
}

/// Get all known peers with nicknames.
///
/// This is retained as the home of the generated [`MobilePeerRecord`] Dart
/// type; Flutter's peer table prefers the single round trip
/// [`crate::mobile_api::get_peers_with_stats`].
///
/// # Errors
/// Returns an error if the peers cannot be loaded.
pub fn get_known_peers() -> Result<Vec<MobilePeerRecord>, String> {
    crate::mobile_node::get_known_peers()
}
