//! User-facing notice, placeholder, and label strings shared by both frontends.
//! Re-exported through `crate::fmt`, so call sites keep using `crate::fmt::*`.

/// User-visible confirmation shown when this device was bound into a user.
#[must_use]
pub fn device_binding_received_notice(user_id: &str) -> String {
    format!(
        "This device was bound into user {}",
        super::peer_id_suffix(user_id)
    )
}

/// Error shown when creating or joining a group fails.
#[must_use]
pub fn group_create_failed_notice(err: &str) -> String {
    format!("Could not create/join group: {err}")
}

/// Confirmation shown after a group invite is accepted locally.
#[must_use]
pub fn group_joined_notice(display_name: &str) -> String {
    format!("Joined group: {display_name}")
}

/// Error shown when a group invite cannot be accepted.
#[must_use]
pub fn group_invite_failed_notice(err: &str) -> String {
    format!("Failed to accept group invite: {err}")
}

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

/// Confirmation shown after leaving a group locally.
#[must_use]
pub fn group_left_notice(display_name: &str) -> String {
    format!("Left group \"{display_name}\".")
}

/// Error shown when leaving a group fails.
#[must_use]
pub fn group_leave_failed_notice(err: &str) -> String {
    format!("Failed to leave group: {err}")
}

/// Validation notice when a message body is empty.
#[must_use]
pub const fn message_body_empty_notice() -> &'static str {
    "Message body cannot be empty"
}

/// Error shown when sending a direct message fails.
#[must_use]
pub fn dm_send_failed_notice(err: &str) -> String {
    format!("Failed to send DM: {err}")
}

/// Error shown when sending a group message fails.
#[must_use]
pub fn group_send_failed_notice(err: &str) -> String {
    format!("Failed to send group message: {err}")
}

/// Error shown when sending a group attachment fails.
#[must_use]
pub fn group_attachment_send_failed_notice(err: &str) -> String {
    format!("Failed to send group attachment: {err}")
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

/// Error shown when editing a message fails.
#[must_use]
pub fn message_edit_failed_notice(err: &str) -> String {
    format!("Could not edit message: {err}")
}

/// Error shown when deleting a message fails.
#[must_use]
pub fn message_delete_failed_notice(err: &str) -> String {
    format!("Could not delete message: {err}")
}

/// Notice shown when an edited message is no longer loaded in memory.
#[must_use]
pub const fn message_edit_stale_notice() -> &'static str {
    "Message edited, but its line is no longer loaded"
}

/// Notice shown when a deleted message is no longer loaded in memory.
#[must_use]
pub const fn message_delete_stale_notice() -> &'static str {
    "Message deleted, but its line is no longer loaded"
}

/// Notice shown when there is no sent message to delete in the conversation.
#[must_use]
pub const fn no_sent_message_to_delete_notice() -> &'static str {
    "No sent message to delete in this conversation"
}

/// Notice shown when there is no sent message to edit in the conversation.
#[must_use]
pub const fn no_sent_message_to_edit_notice() -> &'static str {
    "No sent message to edit in this conversation"
}

/// Error shown when deleting a local share fails.
#[must_use]
pub fn share_delete_failed_notice(err: &str) -> String {
    format!("Could not delete share: {err}")
}

/// Notice shown after a local share was deleted.
#[must_use]
pub fn share_deleted_notice(name: &str) -> String {
    format!("Share deleted: {name}")
}

/// Error shown when creating a local share fails.
#[must_use]
pub fn share_create_failed_notice(err: &str) -> String {
    format!("Could not create share: {err}")
}

/// Notice shown after a local share was created.
#[must_use]
pub fn share_created_notice(name: &str) -> String {
    format!("Share created: {name}")
}

/// Error shown when binding a share folder fails.
#[must_use]
pub fn share_bind_folder_failed_notice(err: &str) -> String {
    format!("Could not bind share folder: {err}")
}

/// Error shown when clearing a share folder binding fails.
#[must_use]
pub fn share_clear_folder_failed_notice(err: &str) -> String {
    format!("Could not clear share folder: {err}")
}

/// Notice shown after a share folder was bound.
#[must_use]
pub fn share_folder_bound_notice(share_id: &str) -> String {
    format!("Folder bound for {share_id}")
}

/// Notice shown after a share folder binding was cleared.
#[must_use]
pub fn share_folder_cleared_notice(share_id: &str) -> String {
    format!("Local folder cleared for {share_id}")
}

/// Error shown when snapshotting a share folder fails.
#[must_use]
pub fn share_snapshot_failed_notice(err: &str) -> String {
    format!("Could not snapshot share folder: {err}")
}

/// Notice shown after a share snapshot was saved.
#[must_use]
pub fn share_snapshot_saved_notice(name: &str, revision: u64) -> String {
    format!("Snapshot saved for {name} (revision {revision})")
}

/// Error shown when adding files to a share fails.
#[must_use]
pub fn share_add_files_failed_notice(err: &str) -> String {
    format!("Could not add share file: {err}")
}

/// Notice shown after files were added to a share.
#[must_use]
pub fn share_files_added_notice(file_count: usize, name: &str, revision: u64) -> String {
    format!("Added {file_count} file(s) to {name} (revision {revision})")
}

/// Notice shown when a share snapshot is requested before a folder is bound.
#[must_use]
pub const fn share_bind_folder_required_notice() -> &'static str {
    "Bind a local folder before taking a snapshot."
}

/// Notice shown when a share action needs a selected share.
#[must_use]
pub const fn no_share_selected_notice() -> &'static str {
    "No share selected"
}

/// Notice shown when the local user identity has not been provisioned.
#[must_use]
pub const fn local_user_not_provisioned_notice() -> &'static str {
    "Local user is not provisioned"
}

/// Notice shown when adding a share file but no path was entered.
#[must_use]
pub const fn share_add_file_path_required_notice() -> &'static str {
    "Enter a local file path to add"
}

/// Notice shown when share discovery is requested without a connected peer.
#[must_use]
pub const fn share_discovery_no_peer_notice() -> &'static str {
    "Connect a peer before discovering shares"
}

/// Notice shown when accepting a discovered share with no selection.
#[must_use]
pub const fn no_discovered_share_selected_notice() -> &'static str {
    "No discovered share selected"
}

/// Notice shown when share discovery was requested from a peer.
#[must_use]
pub fn share_discovery_requested_notice(peer_id: &str) -> String {
    format!("Share discovery requested from {peer_id}")
}

/// Notice shown when requesting a share list fails.
#[must_use]
pub fn share_discovery_request_failed_notice(error: &str) -> String {
    format!("Could not request share list: {error}")
}

/// Notice shown after accepting a discovered share offer.
#[must_use]
pub fn share_discovered_added_notice(name: &str, peer_id: &str) -> String {
    format!("Added {name} from {peer_id}")
}

/// Error shown when accepting a discovered share offer fails.
#[must_use]
pub fn share_discovered_add_failed_notice(error: &str) -> String {
    format!("Could not add discovered share: {error}")
}

/// Notice shown when publishing the initial share revision is requested.
#[must_use]
pub const fn share_initial_revision_no_previous_notice() -> &'static str {
    "The initial revision has no previous version to publish."
}

/// Notice shown when a share publish needs a manifest to be refreshed.
#[must_use]
pub const fn share_manifest_refresh_required_notice() -> &'static str {
    "No manifest received yet. Refresh before publishing."
}

/// Notice shown when a share publish needs a connected peer.
#[must_use]
pub const fn share_publish_peer_required_notice() -> &'static str {
    "No connected peers. Publishing needs a peer."
}

/// Notice shown after share visibility changes.
#[must_use]
pub fn share_visibility_notice(kind: &str, public_write: bool) -> String {
    format!(
        "Share is {kind} (public write: {})",
        if public_write { "yes" } else { "no" }
    )
}

/// Notice shown after a share rename was submitted to a peer.
#[must_use]
pub fn share_rename_submitted_notice(old_path: &str, new_path: &str, peer_id: &str) -> String {
    format!("Renamed {old_path} to {new_path}; submitted to {peer_id}")
}

/// Notice shown after a share snapshot revision was submitted.
#[must_use]
pub fn share_snapshot_submitted_notice(revision: u64, peer_id: &str) -> String {
    format!("Revision {revision} submitted to {peer_id}")
}

/// Notice shown after a share deletion revision was submitted.
#[must_use]
pub fn share_deletion_submitted_notice(count: usize, peer_id: &str) -> String {
    let noun = if count == 1 { "file" } else { "files" };
    format!("Deletion of {count} {noun} submitted to {peer_id}")
}

/// Notice shown after requesting a share manifest from a peer.
#[must_use]
pub fn share_manifest_requested_notice(peer_id: &str) -> String {
    format!("Manifest requested from {peer_id}")
}

/// Error shown when requesting a share manifest fails.
#[must_use]
pub fn share_manifest_request_failed_notice(err: &str) -> String {
    format!("Could not request share manifest: {err}")
}

/// Notice shown after re-advertising a share to a peer.
#[must_use]
pub fn share_readvertised_notice(peer_id: &str) -> String {
    format!("Share re-advertised to {peer_id}")
}

/// Error shown when re-advertising a share fails.
#[must_use]
pub fn share_readvertise_failed_notice(err: &str) -> String {
    format!("Could not re-advertise share: {err}")
}

/// Error shown when building a share offer fails.
#[must_use]
pub fn share_offer_build_failed_notice(err: &str) -> String {
    format!("Could not build share offer: {err}")
}

/// Error shown when changing share visibility fails.
#[must_use]
pub fn share_visibility_change_failed_notice(error: &str) -> String {
    format!("Could not change share visibility: {error}")
}

/// Error shown when adding or updating a share grant fails.
#[must_use]
pub fn share_grant_set_failed_notice(error: &str) -> String {
    format!("Could not set grant: {error}")
}

/// Error shown when revoking a share grant fails.
#[must_use]
pub fn share_grant_revoke_failed_notice(user_id: &str, error: &str) -> String {
    format!("Could not revoke {user_id}: {error}")
}

/// Notice shown when a cached share manifest is stale for publishing.
#[must_use]
pub fn share_manifest_stale_for_publish_notice(share_id: &str) -> String {
    format!("Manifest is stale for {share_id}. Refresh before publishing.")
}

/// Notice shown when a share manifest has no entries to remove.
#[must_use]
pub const fn share_manifest_empty_notice() -> &'static str {
    "The manifest is empty; there is nothing to remove."
}

/// Notice shown after a share revision was submitted for owner review.
#[must_use]
pub fn share_revision_submitted_notice(revision: u64) -> String {
    format!("Submitted revision {revision}; the owner may still reject it.")
}

/// Hint shown when selecting manifest files to remove before publishing.
#[must_use]
pub const fn share_publish_select_files_hint() -> &'static str {
    "Select files to remove from the owner's manifest:"
}

/// Notice shown when revoking a share grant with no selection.
#[must_use]
pub const fn no_share_grant_selected_notice() -> &'static str {
    "No grant selected to revoke"
}

/// Notice shown when a share grant is missing a user id.
#[must_use]
pub const fn share_grant_user_id_required_notice() -> &'static str {
    "Enter a verified user ID"
}

/// Notice shown when publishing deletions with no marked manifest file.
#[must_use]
pub const fn share_manifest_no_deletions_notice() -> &'static str {
    "Mark at least one file with d first"
}

/// Notice shown when publishing a manifest snapshot before one exists.
#[must_use]
pub const fn share_snapshot_required_notice() -> &'static str {
    "Snapshot the shared folder with s first"
}

/// Notice shown when a share action needs a selected connected peer.
#[must_use]
pub const fn share_connected_peer_required_notice() -> &'static str {
    "Select a connected peer before publishing"
}

/// Notice shown when renaming a manifest entry needs a selected connected peer.
#[must_use]
pub const fn share_rename_peer_required_notice() -> &'static str {
    "Select a connected peer before renaming"
}

/// Notice shown when a share action references a missing share.
#[must_use]
pub const fn share_no_longer_exists_notice() -> &'static str {
    "Share no longer exists"
}

/// Notice shown when a manifest file must be selected first.
#[must_use]
pub const fn share_manifest_file_required_notice() -> &'static str {
    "Select a manifest file with Ctrl+Left/Right first"
}

/// Notice shown when renaming a manifest entry with no new path.
#[must_use]
pub const fn share_manifest_new_path_required_notice() -> &'static str {
    "Enter the new manifest path"
}

/// Notice shown when publishing a stale manifest revision.
#[must_use]
pub const fn share_manifest_stale_notice() -> &'static str {
    "Manifest is stale: reload it with r before publishing"
}

/// Notice shown when the manifest store changed before publish.
#[must_use]
pub const fn share_manifest_changed_notice() -> &'static str {
    "Manifest changed in the store: reload it with r"
}

/// Notice shown when publishing a stale snapshot.
#[must_use]
pub const fn share_snapshot_stale_notice() -> &'static str {
    "Snapshot is stale: refresh it with r or s"
}

/// Notice shown when a grant action is used on a non-private share.
#[must_use]
pub const fn share_grants_private_only_notice() -> &'static str {
    "Grants only apply to private shares"
}

/// Notice shown when a non-owner tries to change share visibility.
#[must_use]
pub const fn share_owner_visibility_only_notice() -> &'static str {
    "Only the share owner can change visibility"
}

/// Notice shown when anonymous writes are toggled on a non-public share.
#[must_use]
pub const fn share_public_write_public_only_notice() -> &'static str {
    "Only public shares can allow anonymous writes"
}

/// Notice shown when a share publish needs a share and connected peer.
#[must_use]
pub const fn share_and_peer_required_notice() -> &'static str {
    "Select a share and a connected peer"
}

/// Notice shown when a web upload has no bytes.
#[must_use]
pub const fn share_upload_no_bytes_notice() -> &'static str {
    "No bytes to upload."
}

/// Error shown when picking a folder for a share fails.
#[must_use]
pub fn share_pick_folder_failed_notice(err: &str) -> String {
    format!("Failed to pick folder: {err}")
}

/// Error shown when picking files for a share fails.
#[must_use]
pub fn share_pick_files_failed_notice(err: &str) -> String {
    format!("Failed to pick files: {err}")
}

/// Error shown when uploading a file to a share fails.
#[must_use]
pub fn share_upload_file_failed_notice(err: &str) -> String {
    format!("Failed to upload file: {err}")
}

/// Error shown when publishing a share revision fails.
#[must_use]
pub fn share_publish_failed_notice(err: &str) -> String {
    format!("Publish failed: {err}")
}

/// Notice shown when a message was copied to the clipboard.
#[must_use]
pub const fn message_copied_notice() -> &'static str {
    "Message copied to clipboard"
}

/// Notice shown when messages were copied to the clipboard.
#[must_use]
pub fn messages_copied_notice(count: usize) -> String {
    if count == 1 {
        "1 message copied".to_string()
    } else {
        format!("{count} messages copied")
    }
}

/// Notice shown when there is no message to copy.
#[must_use]
pub const fn no_message_to_copy_notice() -> &'static str {
    "No message to copy"
}

/// Placeholder shown when a chat has no messages yet.
#[must_use]
pub const fn no_messages_yet_placeholder() -> &'static str {
    "No messages yet. Send one!"
}

/// Placeholder shown when the node/service is not running.
#[must_use]
pub const fn service_not_running_placeholder() -> &'static str {
    "Start the service to chat."
}

/// Short status label shown when the service is offline.
#[must_use]
pub const fn offline_label() -> &'static str {
    "Offline"
}

/// Placeholder shown when no file shares exist.
#[must_use]
pub const fn no_shares_yet_placeholder() -> &'static str {
    "No shares yet."
}

/// Label for the latest share-lane event.
#[must_use]
pub fn share_last_event_label(notice: &str) -> String {
    format!("Last event: {notice}")
}

/// Placeholder shown when a share has no manifest yet.
#[must_use]
pub const fn no_share_manifest_placeholder() -> &'static str {
    "No manifest yet."
}

/// Placeholder shown when a share manifest has no entries.
#[must_use]
pub const fn share_manifest_empty_placeholder() -> &'static str {
    "The manifest is empty."
}

/// Placeholder shown when a private share has no explicit grants.
#[must_use]
pub const fn no_share_grants_placeholder() -> &'static str {
    "No explicit grants."
}

/// Placeholder shown when share network actions have no connected peers.
#[must_use]
pub const fn share_network_no_peers_placeholder() -> &'static str {
    "No connected peers. Network actions need a peer."
}

/// Placeholder shown when share discovery has no connected peers.
#[must_use]
pub const fn share_discovery_no_peers_placeholder() -> &'static str {
    "No connected peers. Discovery needs a peer."
}

/// Placeholder shown when no share offers were received yet.
#[must_use]
pub const fn share_discovery_no_offers_placeholder() -> &'static str {
    "No offers received yet. Search a peer to see its shares."
}

/// TUI hint shown when no share offers were discovered yet.
#[must_use]
pub const fn share_discovery_no_offers_tui_hint() -> &'static str {
    "  none | f: ask selected peer for shares"
}

/// Placeholder shown when a share has no local root bound on this device.
#[must_use]
pub const fn share_local_root_not_bound() -> &'static str {
    "Not bound on this device"
}

/// Placeholder shown when a DM conversation has no messages yet.
#[must_use]
pub const fn no_dm_messages_placeholder() -> &'static str {
    "No messages with this peer."
}

/// Placeholder shown when a group conversation has no messages yet.
#[must_use]
pub const fn no_group_messages_placeholder() -> &'static str {
    "No messages in this group yet."
}

/// Placeholder shown when a DM has no broadcast messages from the peer.
#[must_use]
pub const fn no_dm_broadcast_messages_placeholder() -> &'static str {
    "No broadcast messages"
}

/// Notice shown when logs were copied to the clipboard.
#[must_use]
pub const fn logs_copied_notice() -> &'static str {
    "Logs copied to clipboard"
}

/// Notice shown when there are no logs to copy.
#[must_use]
pub const fn logs_nothing_to_copy_notice() -> &'static str {
    "No logs to copy"
}

/// Error shown when copying logs fails.
#[must_use]
pub const fn logs_copy_failed_notice() -> &'static str {
    "Failed to copy logs"
}

/// Error shown when clearing logs fails.
#[must_use]
pub const fn logs_clear_failed_notice() -> &'static str {
    "Failed to clear logs"
}

/// Error shown when copying selected messages fails.
#[must_use]
pub const fn messages_copy_failed_notice() -> &'static str {
    "Failed to copy messages"
}

/// Summary shown after deleting selected sent messages locally.
#[must_use]
pub fn message_delete_summary_notice(deleted: u32, failed: u32) -> String {
    let noun = if deleted == 1 { "message" } else { "messages" };
    let summary = format!("Deleted {deleted} sent {noun} on this device");
    if failed == 0 {
        summary
    } else {
        format!("{summary}; {failed} failed")
    }
}
