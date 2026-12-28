//! Canonical user-facing strings for the FRB/web surface.
//!
//! Split out of [`super`]. Every function delegates to [`crate::fmt`] and is
//! re-exported through `crate::api` so FRB paths are unchanged.

pub(crate) mod message;
pub(crate) mod share;

pub use message::*;
pub use share::*;

pub(crate) mod friend;

pub use friend::*;

/// Placeholder shown when no file shares exist.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_shares_yet_placeholder() -> String {
    crate::fmt::no_shares_yet_placeholder().to_owned()
}

/// Placeholder shown when a share has no manifest yet.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_share_manifest_placeholder() -> String {
    crate::fmt::no_share_manifest_placeholder().to_owned()
}

/// Placeholder shown when a private share has no explicit grants.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_share_grants_placeholder() -> String {
    crate::fmt::no_share_grants_placeholder().to_owned()
}

/// Neutral empty-shares hint for UIs without TUI keybindings.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn empty_shares_hint_neutral(has_discovered_offers: bool) -> String {
    crate::fmt::empty_shares_hint_neutral(has_discovered_offers).to_owned()
}

/// Placeholder shown when a DM conversation has no messages yet.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_dm_messages_placeholder() -> String {
    crate::fmt::no_dm_messages_placeholder().to_owned()
}

/// Placeholder shown when a group conversation has no messages yet.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_group_messages_placeholder() -> String {
    crate::fmt::no_group_messages_placeholder().to_owned()
}

/// Neutral unread-count label shared by frontends.
#[must_use]
pub fn unread_count_label(count: u32) -> Option<String> {
    crate::fmt::unread_count_label(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical notice shown when messages were copied to the clipboard.
#[must_use]
pub fn messages_copied_notice(count: u32) -> String {
    crate::fmt::messages_copied_notice(usize::try_from(count).unwrap_or(usize::MAX))
}

/// Canonical placeholder shown when no logs exist.
#[must_use]
pub fn logs_empty_notice() -> String {
    crate::fmt::logs_empty_notice().to_owned()
}

/// Canonical notice shown when there are no logs to copy.
#[must_use]
pub fn logs_nothing_to_copy_notice() -> String {
    crate::fmt::logs_nothing_to_copy_notice().to_owned()
}

/// Canonical notice shown when logs were copied to the clipboard.
#[must_use]
pub fn logs_copied_notice() -> String {
    crate::fmt::logs_copied_notice().to_owned()
}

/// Canonical error text shown when copying logs fails.
#[must_use]
pub fn logs_copy_failed_notice() -> String {
    crate::fmt::logs_copy_failed_notice().to_owned()
}

/// Canonical error text shown when clearing logs fails.
#[must_use]
pub fn logs_clear_failed_notice() -> String {
    crate::fmt::logs_clear_failed_notice().to_owned()
}

/// Canonical error text shown when copying selected messages fails.
#[must_use]
pub fn messages_copy_failed_notice() -> String {
    crate::fmt::messages_copy_failed_notice().to_owned()
}

/// Canonical error text shown when starting a call fails.
#[must_use]
pub fn call_start_failed_notice(err: &str) -> String {
    crate::fmt::call_start_failed_notice(err)
}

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

/// Canonical notice shown after a network peer was saved.
#[must_use]
pub fn network_peer_saved_notice() -> String {
    crate::fmt::network_peer_saved_notice().to_owned()
}

/// First-run prompt shown when DHT choice is unset.
#[must_use]
pub fn first_run_setup_notice() -> String {
    crate::fmt::first_run_setup_notice().to_owned()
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

/// Placeholder shown when no groups exist.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn empty_group_list_placeholder() -> String {
    crate::fmt::empty_group_list_placeholder().to_owned()
}

/// Placeholder shown when no contacts exist.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_contacts_yet_placeholder() -> String {
    crate::fmt::no_contacts_yet_placeholder().to_owned()
}

/// Placeholder shown when a contact search has no matches.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn no_contacts_match_placeholder() -> String {
    crate::fmt::no_contacts_match_placeholder().to_owned()
}

/// Placeholder shown when the node/service is not running.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn service_not_running_placeholder() -> String {
    crate::fmt::service_not_running_placeholder().to_owned()
}

/// Short status label shown when the service is offline.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn offline_label() -> String {
    crate::fmt::offline_label().to_owned()
}

/// Canonical error text shown when creating a group fails.
#[must_use]
pub fn group_create_failed_notice(err: &str) -> String {
    crate::fmt::group_create_failed_notice(err)
}

/// Canonical confirmation text shown after a group invite is accepted.
#[must_use]
pub fn group_joined_notice(display_name: &str) -> String {
    crate::fmt::group_joined_notice(display_name)
}

/// Canonical error text shown when a group invite cannot be accepted.
#[must_use]
pub fn group_invite_failed_notice(err: &str) -> String {
    crate::fmt::group_invite_failed_notice(err)
}

/// Canonical confirmation text shown after leaving a group locally.
#[must_use]
pub fn group_left_notice(display_name: &str) -> String {
    crate::fmt::group_left_notice(display_name)
}

/// Canonical error text shown when leaving a group fails.
#[must_use]
pub fn group_leave_failed_notice(err: &str) -> String {
    crate::fmt::group_leave_failed_notice(err)
}

/// Title for the local group-leave confirmation dialog.
#[must_use]
pub fn group_leave_confirm_title(display_name: &str) -> String {
    crate::fmt::group_leave_confirm_title(display_name)
}

/// Body for the local group-leave confirmation dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn group_leave_confirm_body() -> String {
    crate::fmt::group_leave_confirm_body().to_owned()
}

/// Confirm button label for the local group-leave dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn group_leave_confirm_button() -> String {
    crate::fmt::group_leave_confirm_button().to_owned()
}

/// Menu label for leaving a group.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn group_leave_menu_label() -> String {
    crate::fmt::group_leave_menu_label().to_owned()
}

/// Canonical error text shown when sending a group message fails.
#[must_use]
pub fn group_send_failed_notice(err: &str) -> String {
    crate::fmt::group_send_failed_notice(err)
}

/// Canonical error text shown when sending a group attachment fails.
#[must_use]
pub fn group_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::group_attachment_send_failed_notice(err)
}
