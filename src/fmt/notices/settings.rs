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
