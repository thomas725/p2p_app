/// Canonical error text shown when a direct invite cannot be generated.
#[must_use]
pub fn direct_invite_generate_failed_notice(error: &str) -> String {
    crate::fmt::direct_invite_generate_failed_notice(error)
}

/// Canonical notice shown after a direct invite is copied.
#[must_use]
pub fn direct_invite_copied_notice() -> String {
    crate::fmt::direct_invite_copied_notice()
}

/// Canonical error text shown when a pasted direct invite is rejected.
#[must_use]
pub fn direct_invite_not_accepted_notice(error: &str) -> String {
    crate::fmt::direct_invite_not_accepted_notice(error)
}

/// Canonical notice shown after a friend request was sent.
#[must_use]
pub fn friend_request_sent_notice(peer_id: &str) -> String {
    crate::fmt::friend_request_sent_notice(peer_id)
}

/// Canonical error text shown when sending a friend request fails.
#[must_use]
pub fn friend_request_send_failed_notice(error: &str) -> String {
    crate::fmt::friend_request_send_failed_notice(error)
}

/// Canonical notice shown when a peer ID lookup starts.
#[must_use]
pub fn peer_lookup_started_notice(peer_id: &str) -> String {
    crate::fmt::peer_lookup_started_notice(peer_id)
}

/// Canonical error text shown when a peer ID lookup fails.
#[must_use]
pub fn peer_lookup_failed_notice(error: &str) -> String {
    crate::fmt::peer_lookup_failed_notice(error)
}

/// Canonical notice shown when a peer lookup has no peer ID.
#[must_use]
pub fn enter_peer_id_to_lookup_notice() -> String {
    crate::fmt::enter_peer_id_to_lookup_notice().to_owned()
}

/// Canonical error text shown when sending a device-binding intro fails.
#[must_use]
pub fn device_intro_send_failed_notice(err: &str) -> String {
    crate::fmt::device_intro_send_failed_notice(err)
}

/// Canonical notice shown when a device-binding intro was sent.
#[must_use]
pub fn device_intro_sent_notice(label: &str) -> String {
    crate::fmt::device_intro_sent_notice(label)
}

/// Section label for pending friend requests.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn friend_requests_section_label(count: u32) -> String {
    crate::fmt::friend_requests_section_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Section label for friends/known-user contacts.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn friends_section_label(count: u32) -> String {
    crate::fmt::friends_section_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Section label for discovered peers.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn discovered_peers_section_label(count: u32) -> String {
    crate::fmt::discovered_peers_section_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Placeholder shown when the friends section is empty.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_friends_yet_placeholder() -> String {
    crate::fmt::no_friends_yet_placeholder().to_owned()
}

/// Placeholder shown when there are no pending friend requests.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_pending_friend_requests_placeholder() -> String {
    crate::fmt::no_pending_friend_requests_placeholder().to_owned()
}

/// Placeholder shown when the discovered-peers section is empty.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_discovered_peers_placeholder() -> String {
    crate::fmt::no_discovered_peers_placeholder().to_owned()
}

/// Placeholder for the contacts list: no-match when searching, else no-contacts-yet.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn contacts_empty_placeholder(search_active: bool) -> String {
    crate::fmt::contacts_empty_placeholder(search_active).to_owned()
}
