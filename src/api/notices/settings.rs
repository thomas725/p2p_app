/// Canonical error text shown when notification settings cannot be saved.
#[must_use]
pub fn settings_notification_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_notification_not_saved_notice(error)
}

/// Canonical error text shown when the DHT mode cannot be saved.
#[must_use]
pub fn settings_dht_mode_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_dht_mode_not_saved_notice(error)
}

/// Canonical error text shown when public DHT addresses cannot be saved.
#[must_use]
pub fn settings_dht_addresses_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_dht_addresses_not_saved_notice(error)
}

/// Canonical error text shown when the theme cannot be saved.
#[must_use]
pub fn settings_theme_not_saved_notice(error: &str) -> String {
    crate::fmt::settings_theme_not_saved_notice(error)
}
