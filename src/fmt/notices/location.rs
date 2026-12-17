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
