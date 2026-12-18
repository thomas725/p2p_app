/// Canonical notice shown after a network peer was saved.
#[must_use]
pub fn network_peer_saved_notice() -> String {
    crate::fmt::network_peer_saved_notice().to_owned()
}

/// Canonical error text shown when a network peer cannot be saved.
#[must_use]
pub fn network_peer_not_saved_notice(error: &str) -> String {
    crate::fmt::network_peer_not_saved_notice(error)
}

/// Canonical error text shown when a network peer cannot be removed.
#[must_use]
pub fn network_peer_not_removed_notice(error: &str) -> String {
    crate::fmt::network_peer_not_removed_notice(error)
}

/// Canonical notice shown while a manual dial starts.
#[must_use]
pub fn dialing_peer_notice(address: &str) -> String {
    crate::fmt::dialing_peer_notice(address)
}

/// Canonical error text shown when a manual dial fails.
#[must_use]
pub fn dial_peer_failed_notice(address: &str, error: &str) -> String {
    crate::fmt::dial_peer_failed_notice(address, error)
}
