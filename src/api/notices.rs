//! Canonical user-facing strings for the FRB/web surface.
//!
//! Split out of [`super`]. Every function delegates to [`crate::fmt`] and is
//! re-exported through `crate::api` so FRB paths are unchanged.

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

/// Canonical validation notice shown when a message body is empty.
#[must_use]
pub fn message_body_empty_notice() -> String {
    crate::fmt::message_body_empty_notice().to_owned()
}

/// Canonical error text shown when sending a direct message fails.
#[must_use]
pub fn dm_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_send_failed_notice(err)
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

/// Canonical error text shown when sending a direct-message attachment fails.
#[must_use]
pub fn dm_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::dm_attachment_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast fails.
#[must_use]
pub fn broadcast_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_send_failed_notice(err)
}

/// Canonical error text shown when sending a broadcast attachment fails.
#[must_use]
pub fn broadcast_attachment_send_failed_notice(err: &str) -> String {
    crate::fmt::broadcast_attachment_send_failed_notice(err)
}

/// Canonical error text shown when starting a call fails.
#[must_use]
pub fn call_start_failed_notice(err: &str) -> String {
    crate::fmt::call_start_failed_notice(err)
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

/// Canonical error text shown when editing a message fails.
#[must_use]
pub fn message_edit_failed_notice(err: &str) -> String {
    crate::fmt::message_edit_failed_notice(err)
}

/// Canonical error text shown when deleting a message fails.
#[must_use]
pub fn message_delete_failed_notice(err: &str) -> String {
    crate::fmt::message_delete_failed_notice(err)
}

/// Canonical error text shown when deleting a local share fails.
#[must_use]
pub fn share_delete_failed_notice(err: &str) -> String {
    crate::fmt::share_delete_failed_notice(err)
}

/// Canonical notice shown after a local share was deleted.
#[must_use]
pub fn share_deleted_notice(name: &str) -> String {
    crate::fmt::share_deleted_notice(name)
}

/// Canonical error text shown when creating a local share fails.
#[must_use]
pub fn share_create_failed_notice(err: &str) -> String {
    crate::fmt::share_create_failed_notice(err)
}

/// Canonical notice shown after a local share was created.
#[must_use]
pub fn share_created_notice(name: &str) -> String {
    crate::fmt::share_created_notice(name)
}

/// Canonical error text shown when binding a share folder fails.
#[must_use]
pub fn share_bind_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_bind_folder_failed_notice(err)
}

/// Canonical error text shown when clearing a share folder binding fails.
#[must_use]
pub fn share_clear_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_clear_folder_failed_notice(err)
}

/// Canonical error text shown when snapshotting a share folder fails.
#[must_use]
pub fn share_snapshot_failed_notice(err: &str) -> String {
    crate::fmt::share_snapshot_failed_notice(err)
}

/// Canonical error text shown when adding files to a share fails.
#[must_use]
pub fn share_add_files_failed_notice(err: &str) -> String {
    crate::fmt::share_add_files_failed_notice(err)
}

/// Canonical notice shown when a share snapshot is requested before a folder is bound.
#[must_use]
pub fn share_bind_folder_required_notice() -> String {
    crate::fmt::share_bind_folder_required_notice().to_owned()
}

/// Canonical notice shown when a web upload has no bytes.
#[must_use]
pub fn share_upload_no_bytes_notice() -> String {
    crate::fmt::share_upload_no_bytes_notice().to_owned()
}

/// Canonical error text shown when picking a folder for a share fails.
#[must_use]
pub fn share_pick_folder_failed_notice(err: &str) -> String {
    crate::fmt::share_pick_folder_failed_notice(err)
}

/// Canonical error text shown when picking files for a share fails.
#[must_use]
pub fn share_pick_files_failed_notice(err: &str) -> String {
    crate::fmt::share_pick_files_failed_notice(err)
}

/// Canonical error text shown when uploading a file to a share fails.
#[must_use]
pub fn share_upload_file_failed_notice(err: &str) -> String {
    crate::fmt::share_upload_file_failed_notice(err)
}

/// Canonical error text shown when publishing a share revision fails.
#[must_use]
pub fn share_publish_failed_notice(err: &str) -> String {
    crate::fmt::share_publish_failed_notice(err)
}

/// Canonical notice shown when publishing the initial share revision is requested.
#[must_use]
pub fn share_initial_revision_no_previous_notice() -> String {
    crate::fmt::share_initial_revision_no_previous_notice().to_owned()
}

/// Canonical notice shown when a share publish needs a manifest to be refreshed.
#[must_use]
pub fn share_manifest_refresh_required_notice() -> String {
    crate::fmt::share_manifest_refresh_required_notice().to_owned()
}

/// Canonical notice shown when a share publish needs a connected peer.
#[must_use]
pub fn share_publish_peer_required_notice() -> String {
    crate::fmt::share_publish_peer_required_notice().to_owned()
}

/// Canonical notice shown when a share rename needs a connected peer.
#[must_use]
pub fn share_rename_peer_required_notice() -> String {
    crate::fmt::share_rename_peer_required_notice().to_owned()
}

/// Canonical notice shown after share visibility changes.
#[must_use]
pub fn share_visibility_notice(kind: &str, public_write: bool) -> String {
    crate::fmt::share_visibility_notice(kind, public_write)
}

/// Canonical notice shown after a share rename was submitted.
#[must_use]
pub fn share_rename_submitted_notice(old_path: &str, new_path: &str, peer_id: &str) -> String {
    crate::fmt::share_rename_submitted_notice(old_path, new_path, peer_id)
}

/// Canonical notice shown after a share snapshot revision was submitted.
#[must_use]
pub fn share_snapshot_submitted_notice(revision: u64, peer_id: &str) -> String {
    crate::fmt::share_snapshot_submitted_notice(revision, peer_id)
}

/// Canonical notice shown after a share deletion revision was submitted.
#[must_use]
pub fn share_deletion_submitted_notice(count: u64, peer_id: &str) -> String {
    crate::fmt::share_deletion_submitted_notice(
        usize::try_from(count).unwrap_or(usize::MAX),
        peer_id,
    )
}

/// Canonical notice shown after requesting a share manifest.
#[must_use]
pub fn share_manifest_requested_notice(peer_id: &str) -> String {
    crate::fmt::share_manifest_requested_notice(peer_id)
}

/// Canonical notice shown when requesting a share manifest fails.
#[must_use]
pub fn share_manifest_request_failed_notice(error: &str) -> String {
    crate::fmt::share_manifest_request_failed_notice(error)
}

/// Canonical notice shown after re-advertising a share.
#[must_use]
pub fn share_readvertised_notice(peer_id: &str) -> String {
    crate::fmt::share_readvertised_notice(peer_id)
}

/// Canonical notice shown when re-advertising a share fails.
#[must_use]
pub fn share_readvertise_failed_notice(error: &str) -> String {
    crate::fmt::share_readvertise_failed_notice(error)
}

/// Canonical notice shown when building a share offer fails.
#[must_use]
pub fn share_offer_build_failed_notice(error: &str) -> String {
    crate::fmt::share_offer_build_failed_notice(error)
}

/// Canonical notice shown after share discovery was requested from a peer.
#[must_use]
pub fn share_discovery_requested_notice(peer_id: &str) -> String {
    crate::fmt::share_discovery_requested_notice(peer_id)
}

/// Canonical notice shown when requesting a share list fails.
#[must_use]
pub fn share_discovery_request_failed_notice(error: &str) -> String {
    crate::fmt::share_discovery_request_failed_notice(error)
}

/// Canonical notice shown after accepting a discovered share offer.
#[must_use]
pub fn share_discovered_added_notice(name: &str, peer_id: &str) -> String {
    crate::fmt::share_discovered_added_notice(name, peer_id)
}

/// Canonical notice shown when accepting a discovered share offer fails.
#[must_use]
pub fn share_discovered_add_failed_notice(error: &str) -> String {
    crate::fmt::share_discovered_add_failed_notice(error)
}

/// Canonical error shown when changing share visibility fails.
#[must_use]
pub fn share_visibility_change_failed_notice(error: &str) -> String {
    crate::fmt::share_visibility_change_failed_notice(error)
}

/// Canonical error shown when adding or updating a share grant fails.
#[must_use]
pub fn share_grant_set_failed_notice(error: &str) -> String {
    crate::fmt::share_grant_set_failed_notice(error)
}

/// Canonical error shown when revoking a share grant fails.
#[must_use]
pub fn share_grant_revoke_failed_notice(user_id: &str, error: &str) -> String {
    crate::fmt::share_grant_revoke_failed_notice(user_id, error)
}

/// Canonical notice shown when a cached share manifest is stale for publishing.
#[must_use]
pub fn share_manifest_stale_for_publish_notice(share_id: &str) -> String {
    crate::fmt::share_manifest_stale_for_publish_notice(share_id)
}

/// Canonical notice shown when a share manifest has no entries to remove.
#[must_use]
pub fn share_manifest_empty_notice() -> String {
    crate::fmt::share_manifest_empty_notice().to_owned()
}

/// Canonical notice shown after a share revision was submitted for owner review.
#[must_use]
pub fn share_revision_submitted_notice(revision: u64) -> String {
    crate::fmt::share_revision_submitted_notice(revision)
}

/// Canonical hint shown when selecting manifest files to remove before publishing.
#[must_use]
pub fn share_publish_select_files_hint() -> String {
    crate::fmt::share_publish_select_files_hint().to_owned()
}

/// Placeholder shown when a chat has no messages yet.
#[must_use]
pub fn no_messages_yet_placeholder() -> String {
    crate::fmt::no_messages_yet_placeholder().to_owned()
}

/// Placeholder shown when the node/service is not running.
#[must_use]
pub fn service_not_running_placeholder() -> String {
    crate::fmt::service_not_running_placeholder().to_owned()
}

/// Short status label shown when the service is offline.
#[must_use]
pub fn offline_label() -> String {
    crate::fmt::offline_label().to_owned()
}

/// Placeholder shown when no file shares exist.
#[must_use]
pub fn no_shares_yet_placeholder() -> String {
    crate::fmt::no_shares_yet_placeholder().to_owned()
}

/// Label for the latest share-lane event.
#[must_use]
pub fn share_last_event_label(notice: &str) -> String {
    crate::fmt::share_last_event_label(notice)
}

/// Placeholder shown when a share has no manifest yet.
#[must_use]
pub fn no_share_manifest_placeholder() -> String {
    crate::fmt::no_share_manifest_placeholder().to_owned()
}

/// Placeholder shown when a share manifest has no entries.
#[must_use]
pub fn share_manifest_empty_placeholder() -> String {
    crate::fmt::share_manifest_empty_placeholder().to_owned()
}

/// Placeholder shown when a private share has no explicit grants.
#[must_use]
pub fn no_share_grants_placeholder() -> String {
    crate::fmt::no_share_grants_placeholder().to_owned()
}

/// Placeholder shown when share network actions have no connected peers.
#[must_use]
pub fn share_network_no_peers_placeholder() -> String {
    crate::fmt::share_network_no_peers_placeholder().to_owned()
}

/// Placeholder shown when share discovery has no connected peers.
#[must_use]
pub fn share_discovery_no_peers_placeholder() -> String {
    crate::fmt::share_discovery_no_peers_placeholder().to_owned()
}

/// Placeholder shown when no share offers were received yet.
#[must_use]
pub fn share_discovery_no_offers_placeholder() -> String {
    crate::fmt::share_discovery_no_offers_placeholder().to_owned()
}

/// Placeholder shown when a share has no local root bound on this device.
#[must_use]
pub fn share_local_root_not_bound() -> String {
    crate::fmt::share_local_root_not_bound().to_owned()
}

/// Neutral empty-shares hint for UIs without TUI keybindings.
#[must_use]
pub fn empty_shares_hint_neutral(has_discovered_offers: bool) -> String {
    crate::fmt::empty_shares_hint_neutral(has_discovered_offers).to_owned()
}

/// Placeholder shown when a DM conversation has no messages yet.
#[must_use]
pub fn no_dm_messages_placeholder() -> String {
    crate::fmt::no_dm_messages_placeholder().to_owned()
}

/// Placeholder shown when a group conversation has no messages yet.
#[must_use]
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

/// Canonical summary shown after deleting selected sent messages locally.
#[must_use]
pub fn message_delete_summary_notice(deleted: u32, failed: u32) -> String {
    crate::fmt::message_delete_summary_notice(deleted, failed)
}

/// Title for the local message-delete confirmation dialog.
#[must_use]
pub fn delete_message_confirm_title(count: u32) -> String {
    crate::fmt::delete_message_confirm_title(count)
}

/// Body for the local message-delete confirmation dialog.
#[must_use]
pub const fn delete_message_confirm_body() -> &'static str {
    crate::fmt::delete_message_confirm_body()
}

/// Confirm button label for the local message-delete dialog.
#[must_use]
pub const fn delete_message_confirm_button() -> &'static str {
    crate::fmt::delete_message_confirm_button()
}

/// Placeholder shown when no groups exist.
#[must_use]
pub const fn empty_group_list_placeholder() -> &'static str {
    crate::fmt::empty_group_list_placeholder()
}

/// Placeholder shown when no contacts exist.
#[must_use]
pub const fn no_contacts_yet_placeholder() -> &'static str {
    crate::fmt::no_contacts_yet_placeholder()
}

/// Placeholder shown when a contact search has no matches.
#[must_use]
pub const fn no_contacts_match_placeholder() -> &'static str {
    crate::fmt::no_contacts_match_placeholder()
}
