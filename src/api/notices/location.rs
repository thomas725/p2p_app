/// Canonical error text shown when a location track cannot be loaded.
#[must_use]
pub fn location_track_load_failed_notice(peer_id: &str, error: &str) -> String {
    crate::fmt::location_track_load_failed_notice(peer_id, error)
}

/// Canonical error text shown when a location track cannot be exported.
#[must_use]
pub fn location_track_export_failed_notice(error: &str) -> String {
    crate::fmt::location_track_export_failed_notice(error)
}

/// Canonical error text shown when location settings cannot be loaded.
#[must_use]
pub fn location_settings_load_failed_notice(error: &str) -> String {
    crate::fmt::location_settings_load_failed_notice(error)
}

/// Canonical error text shown when location sharing cannot be started.
#[must_use]
pub fn location_share_failed_notice(error: &str) -> String {
    crate::fmt::location_share_failed_notice(error)
}

/// Canonical error text shown when location sharing cannot be stopped.
#[must_use]
pub fn location_share_stop_failed_notice(error: &str) -> String {
    crate::fmt::location_share_stop_failed_notice(error)
}
