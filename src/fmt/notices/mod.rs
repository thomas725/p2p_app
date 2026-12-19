//! User-facing notice strings, grouped by domain.

mod group;
mod message;
mod peer;
mod share;

pub use group::*;
pub use message::*;
pub use peer::*;
pub use share::*;

/// Error shown when a direct invite cannot be generated.
#[must_use]
pub fn direct_invite_generate_failed_notice(error: &str) -> String {
    format!("Could not generate invite: {error}")
}

/// Notice shown after a direct invite is copied to the clipboard.
#[must_use]
pub fn direct_invite_copied_notice() -> String {
    "Direct invite copied to clipboard".to_string()
}

/// Error shown when a pasted direct invite is rejected.
#[must_use]
pub fn direct_invite_not_accepted_notice(error: &str) -> String {
    format!("Invite not accepted: {error}")
}

/// Error shown when a location track cannot be loaded for a device.
#[must_use]
pub fn location_track_load_failed_notice(peer_id: &str, error: &str) -> String {
    format!("Could not load location track for {peer_id}: {error}")
}

/// Error shown when a location track cannot be exported.
#[must_use]
pub fn location_track_export_failed_notice(error: &str) -> String {
    format!("Could not export location track: {error}")
}

/// Error shown when location-sharing settings cannot be loaded.
#[must_use]
pub fn location_settings_load_failed_notice(error: &str) -> String {
    format!("Could not load location settings: {error}")
}

/// Error shown when location sharing cannot be started.
#[must_use]
pub fn location_share_failed_notice(error: &str) -> String {
    format!("Could not share location: {error}")
}

/// Error shown when location sharing cannot be stopped.
#[must_use]
pub fn location_share_stop_failed_notice(error: &str) -> String {
    format!("Could not stop sharing: {error}")
}

/// Error shown when notification settings cannot be saved.
#[must_use]
pub fn settings_notification_not_saved_notice(error: &str) -> String {
    format!("Notification setting not saved: {error}")
}

/// Error shown when the DHT mode cannot be saved.
#[must_use]
pub fn settings_dht_mode_not_saved_notice(error: &str) -> String {
    format!("DHT mode not saved: {error}")
}

/// Error shown when public DHT addresses cannot be saved.
#[must_use]
pub fn settings_dht_addresses_not_saved_notice(error: &str) -> String {
    format!("DHT addresses not saved: {error}")
}

/// Error shown when the theme cannot be saved.
#[must_use]
pub fn settings_theme_not_saved_notice(error: &str) -> String {
    format!("Theme not saved: {error}")
}

/// Notice shown after a network peer was saved.
#[must_use]
pub const fn network_peer_saved_notice() -> &'static str {
    "Network peer saved \u{2014} applies on the next node start"
}

/// Error shown when a network peer cannot be saved.
#[must_use]
pub fn network_peer_not_saved_notice(error: &str) -> String {
    format!("Network peer not saved: {error}")
}

/// Error shown when a network peer cannot be removed.
#[must_use]
pub fn network_peer_not_removed_notice(error: &str) -> String {
    format!("Network peer not removed: {error}")
}
