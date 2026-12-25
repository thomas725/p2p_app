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

/// Title for the local share-delete confirmation dialog.
#[must_use]
pub fn share_delete_confirm_title(name: &str) -> String {
    format!("Delete share \"{name}\"?")
}

/// Body for the local share-delete confirmation dialog.
#[must_use]
pub const fn share_delete_confirm_body() -> &'static str {
    "This removes the share, its entries and grants from this device. Files in the bound folder and stored blobs are kept; peers that already accepted the share keep their copy."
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

/// Display label for a share's local root.
#[must_use]
pub fn share_local_root_label(local_root: Option<&str>) -> String {
    local_root
        .unwrap_or(share_local_root_not_bound())
        .to_string()
}

/// Display label for a boolean public-write flag.
#[must_use]
pub const fn share_public_write_label(public_write: bool) -> &'static str {
    if public_write { "yes" } else { "no" }
}

/// Shared share-list subtitle/meta line used by frontends.
#[must_use]
pub fn share_list_meta(kind_label: &str, revision: u64, has_local_root: bool) -> String {
    let mut meta = format!("{kind_label} · rev {revision}");
    if has_local_root {
        meta.push_str(" · bound");
    }
    meta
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

/// Placeholder shown when no logs exist.
#[must_use]
pub const fn logs_empty_notice() -> &'static str {
    "No logs yet"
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
