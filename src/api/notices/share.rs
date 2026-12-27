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

/// Title for the local share-delete confirmation dialog.
#[must_use]
pub fn share_delete_confirm_title(name: &str) -> String {
    crate::fmt::share_delete_confirm_title(name)
}

/// Body for the local share-delete confirmation dialog.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_delete_confirm_body() -> String {
    crate::fmt::share_delete_confirm_body().to_owned()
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

/// Label for the latest share-lane event.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_last_event_label(notice: &str) -> String {
    crate::fmt::share_last_event_label(notice)
}

/// Placeholder shown when a share manifest has no entries.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_manifest_empty_placeholder() -> String {
    crate::fmt::share_manifest_empty_placeholder().to_owned()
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
