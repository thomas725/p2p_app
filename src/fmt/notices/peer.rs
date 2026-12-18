/// User-visible confirmation shown when this device was bound into a user.
#[must_use]
pub fn device_binding_received_notice(user_id: &str) -> String {
    format!(
        "This device was bound into user {}",
        crate::fmt::peer_id_suffix(user_id)
    )
}

/// Notice shown while a manual dial to a peer address starts.
#[must_use]
pub fn dialing_peer_notice(address: &str) -> String {
    format!("Dialing {address}\u{2026}")
}

/// Error shown when a manual dial to a peer address fails.
#[must_use]
pub fn dial_peer_failed_notice(address: &str, error: &str) -> String {
    format!("Could not dial {address}: {error}")
}

/// Notice shown after a friend request was sent to a peer.
#[must_use]
pub fn friend_request_sent_notice(peer_id: &str) -> String {
    format!("Friend request sent to {peer_id}")
}

/// Error shown when sending a friend request fails.
#[must_use]
pub fn friend_request_send_failed_notice(error: &str) -> String {
    format!("Friend request failed: {error}")
}

/// Notice shown when a peer ID lookup starts.
#[must_use]
pub fn peer_lookup_started_notice(peer_id: &str) -> String {
    format!("Looking up {peer_id}\u{2026}")
}

/// Error shown when a peer ID lookup fails.
#[must_use]
pub fn peer_lookup_failed_notice(error: &str) -> String {
    format!("Peer lookup failed: {error}")
}

/// Notice shown when a peer lookup is submitted without a peer ID.
#[must_use]
pub const fn enter_peer_id_to_lookup_notice() -> &'static str {
    "Enter a peer ID to look up"
}

/// Error shown when sending a direct message fails.
#[must_use]
pub fn dm_send_failed_notice(err: &str) -> String {
    format!("Failed to send DM: {err}")
}

/// Error shown when sending a direct-message attachment fails.
#[must_use]
pub fn dm_attachment_send_failed_notice(err: &str) -> String {
    format!("Failed to send DM attachment: {err}")
}

/// Error shown when sending a broadcast fails.
#[must_use]
pub fn broadcast_send_failed_notice(err: &str) -> String {
    format!("Failed to send broadcast: {err}")
}

/// Error shown when sending a broadcast attachment fails.
#[must_use]
pub fn broadcast_attachment_send_failed_notice(err: &str) -> String {
    format!("Failed to send broadcast attachment: {err}")
}

/// Error shown when starting a call fails.
#[must_use]
pub fn call_start_failed_notice(err: &str) -> String {
    format!("Failed to start call: {err}")
}

/// Error shown when sending a device-binding intro fails.
#[must_use]
pub fn device_intro_send_failed_notice(err: &str) -> String {
    format!("Failed to send device intro: {err}")
}

/// Notice shown when a device-binding intro was sent.
#[must_use]
pub fn device_intro_sent_notice(label: &str) -> String {
    format!("Device intro sent to {label}")
}

/// Section label for pending friend requests.
#[must_use]
pub fn friend_requests_section_label(count: usize) -> String {
    format!("Friend requests ({count})")
}

/// Section label for friends/known-user contacts.
#[must_use]
pub fn friends_section_label(count: usize) -> String {
    format!("Friends ({count})")
}

/// Section label for discovered peers.
#[must_use]
pub fn discovered_peers_section_label(count: usize) -> String {
    format!("Discovered peers ({count})")
}

/// Placeholder shown when the friends section is empty.
#[must_use]
pub const fn no_friends_yet_placeholder() -> &'static str {
    "No friends yet."
}

/// Placeholder shown when there are no pending friend requests.
#[must_use]
pub const fn no_pending_friend_requests_placeholder() -> &'static str {
    "No pending friend requests."
}

/// Placeholder shown when the discovered-peers section is empty.
#[must_use]
pub const fn no_discovered_peers_placeholder() -> &'static str {
    "No discovered peers."
}
