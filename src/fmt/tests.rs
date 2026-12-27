use super::*;

#[test]
fn message_notice_strings_are_stable() {
    assert_eq!(message_body_empty_notice(), "Message body cannot be empty");
    assert_eq!(
        message_edit_failed_notice("boom"),
        "Could not edit message: boom"
    );
    assert_eq!(
        message_delete_failed_notice("boom"),
        "Could not delete message: boom"
    );
    assert_eq!(
        message_edit_stale_notice(),
        "Message edited, but its line is no longer loaded"
    );
    assert_eq!(
        message_delete_stale_notice(),
        "Message deleted, but its line is no longer loaded"
    );
    assert_eq!(
        no_sent_message_to_delete_notice(),
        "No sent message to delete in this conversation"
    );
    assert_eq!(
        no_sent_message_to_edit_notice(),
        "No sent message to edit in this conversation"
    );
    assert_eq!(
        message_delete_summary_notice(1, 0),
        "Deleted 1 sent message on this device"
    );
    assert_eq!(
        message_delete_summary_notice(2, 0),
        "Deleted 2 sent messages on this device"
    );
    assert_eq!(
        message_delete_summary_notice(1, 2),
        "Deleted 1 sent message on this device; 2 failed"
    );
}

#[test]
fn share_delete_create_bind_notice_strings_are_stable() {
    assert_eq!(
        share_delete_failed_notice("db locked"),
        "Could not delete share: db locked"
    );
    assert_eq!(share_deleted_notice("Docs"), "Share deleted: Docs");
    assert_eq!(
        share_create_failed_notice("db locked"),
        "Could not create share: db locked"
    );
    assert_eq!(share_created_notice("Docs"), "Share created: Docs");
    assert_eq!(
        share_bind_folder_failed_notice("bad path"),
        "Could not bind share folder: bad path"
    );
    assert_eq!(
        share_clear_folder_failed_notice("db"),
        "Could not clear share folder: db"
    );
    assert_eq!(
        share_folder_bound_notice("share-1"),
        "Folder bound for share-1"
    );
    assert_eq!(
        share_folder_cleared_notice("share-1"),
        "Local folder cleared for share-1"
    );
    assert_eq!(
        share_snapshot_failed_notice("io"),
        "Could not snapshot share folder: io"
    );
    assert_eq!(
        share_snapshot_saved_notice("Docs", 3),
        "Snapshot saved for Docs (revision 3)"
    );
    assert_eq!(
        share_add_files_failed_notice("missing"),
        "Could not add share file: missing"
    );
    assert_eq!(
        share_files_added_notice(2, "Docs", 4),
        "Added 2 file(s) to Docs (revision 4)"
    );
    assert_eq!(
        share_bind_folder_required_notice(),
        "Bind a local folder before taking a snapshot."
    );
}

#[test]
fn share_discovery_publish_notice_strings_are_stable() {
    assert_eq!(no_share_selected_notice(), "No share selected");
    assert_eq!(
        local_user_not_provisioned_notice(),
        "Local user is not provisioned"
    );
    assert_eq!(
        share_add_file_path_required_notice(),
        "Enter a local file path to add"
    );
    assert_eq!(
        share_discovery_no_peer_notice(),
        "Connect a peer before discovering shares"
    );
    assert_eq!(
        no_discovered_share_selected_notice(),
        "No discovered share selected"
    );
    assert_eq!(
        share_discovery_requested_notice("peer-a"),
        "Share discovery requested from peer-a"
    );
    assert_eq!(
        share_discovery_request_failed_notice("boom"),
        "Could not request share list: boom"
    );
    assert_eq!(
        share_discovered_added_notice("Docs", "peer-a"),
        "Added Docs from peer-a"
    );
    assert_eq!(
        share_discovered_add_failed_notice("boom"),
        "Could not add discovered share: boom"
    );
    assert_eq!(
        share_initial_revision_no_previous_notice(),
        "The initial revision has no previous version to publish."
    );
    assert_eq!(
        share_manifest_refresh_required_notice(),
        "No manifest received yet. Refresh before publishing."
    );
    assert_eq!(
        share_publish_peer_required_notice(),
        "No connected peers. Publishing needs a peer."
    );
    assert_eq!(
        share_manifest_stale_for_publish_notice("share-a"),
        "Manifest is stale for share-a. Refresh before publishing."
    );
    assert_eq!(
        share_manifest_empty_notice(),
        "The manifest is empty; there is nothing to remove."
    );
    assert_eq!(
        share_revision_submitted_notice(2),
        "Submitted revision 2; the owner may still reject it."
    );
    assert_eq!(
        share_publish_select_files_hint(),
        "Select files to remove from the owner's manifest:"
    );
}

#[test]
fn share_visibility_and_grant_notice_strings_are_stable() {
    assert_eq!(
        share_visibility_notice("public", false),
        "Share is public (public write: no)"
    );
    assert_eq!(
        share_visibility_notice("private", true),
        "Share is private (public write: yes)"
    );
    assert_eq!(
        share_rename_submitted_notice("old.txt", "new.txt", "peer-1"),
        "Renamed old.txt to new.txt; submitted to peer-1"
    );
    assert_eq!(
        share_snapshot_submitted_notice(3, "peer-1"),
        "Revision 3 submitted to peer-1"
    );
    assert_eq!(
        share_deletion_submitted_notice(1, "peer-1"),
        "Deletion of 1 file submitted to peer-1"
    );
    assert_eq!(
        share_deletion_submitted_notice(2, "peer-1"),
        "Deletion of 2 files submitted to peer-1"
    );
    assert_eq!(
        share_visibility_change_failed_notice("denied"),
        "Could not change share visibility: denied"
    );
    assert_eq!(
        share_grant_set_failed_notice("bad id"),
        "Could not set grant: bad id"
    );
    assert_eq!(
        share_grant_revoke_failed_notice("user-2", "nope"),
        "Could not revoke user-2: nope"
    );
    assert_eq!(
        no_share_grant_selected_notice(),
        "No grant selected to revoke"
    );
    assert_eq!(
        share_grant_user_id_required_notice(),
        "Enter a verified user ID"
    );
    assert_eq!(
        share_manifest_no_deletions_notice(),
        "Mark at least one file with d first"
    );
    assert_eq!(
        share_snapshot_required_notice(),
        "Snapshot the shared folder with s first"
    );
    assert_eq!(
        share_connected_peer_required_notice(),
        "Select a connected peer before publishing"
    );
    assert_eq!(
        share_rename_peer_required_notice(),
        "Select a connected peer before renaming"
    );
    assert_eq!(share_no_longer_exists_notice(), "Share no longer exists");
    assert_eq!(
        share_manifest_file_required_notice(),
        "Select a manifest file with Ctrl+Left/Right first"
    );
    assert_eq!(no_share_grants_placeholder(), "No explicit grants.");
    assert_eq!(
        share_network_no_peers_placeholder(),
        "No connected peers. Network actions need a peer."
    );
    assert_eq!(
        share_manifest_new_path_required_notice(),
        "Enter the new manifest path"
    );
}

#[test]
fn share_manifest_and_upload_notice_strings_are_stable() {
    assert_eq!(
        share_manifest_stale_notice(),
        "Manifest is stale: reload it with r before publishing"
    );
    assert_eq!(
        share_manifest_changed_notice(),
        "Manifest changed in the store: reload it with r"
    );
    assert_eq!(
        share_snapshot_stale_notice(),
        "Snapshot is stale: refresh it with r or s"
    );
    assert_eq!(
        share_grants_private_only_notice(),
        "Grants only apply to private shares"
    );
    assert_eq!(
        share_owner_visibility_only_notice(),
        "Only the share owner can change visibility"
    );
    assert_eq!(
        share_public_write_public_only_notice(),
        "Only public shares can allow anonymous writes"
    );
    assert_eq!(
        share_and_peer_required_notice(),
        "Select a share and a connected peer"
    );
    assert_eq!(share_upload_no_bytes_notice(), "No bytes to upload.");
    assert_eq!(
        share_pick_folder_failed_notice("denied"),
        "Failed to pick folder: denied"
    );
    assert_eq!(
        share_pick_files_failed_notice("denied"),
        "Failed to pick files: denied"
    );
    assert_eq!(
        share_upload_file_failed_notice("io"),
        "Failed to upload file: io"
    );
    assert_eq!(
        share_publish_failed_notice("rejected"),
        "Publish failed: rejected"
    );
}

#[test]
fn share_network_action_notice_strings_are_stable() {
    assert_eq!(
        share_manifest_requested_notice("peer-1"),
        "Manifest requested from peer-1"
    );
    assert_eq!(
        share_manifest_request_failed_notice("boom"),
        "Could not request share manifest: boom"
    );
    assert_eq!(
        share_readvertised_notice("peer-1"),
        "Share re-advertised to peer-1"
    );
    assert_eq!(
        share_readvertise_failed_notice("boom"),
        "Could not re-advertise share: boom"
    );
    assert_eq!(
        share_offer_build_failed_notice("boom"),
        "Could not build share offer: boom"
    );
}

#[test]
fn direct_invite_generate_failed_notice_string_is_stable() {
    assert_eq!(
        direct_invite_generate_failed_notice("boom"),
        "Could not generate invite: boom"
    );
}

#[test]
fn direct_invite_copied_notice_string_is_stable() {
    assert_eq!(
        direct_invite_copied_notice(),
        "Direct invite copied to clipboard"
    );
}

#[test]
fn direct_invite_not_accepted_notice_string_is_stable() {
    assert_eq!(
        direct_invite_not_accepted_notice("boom"),
        "Invite not accepted: boom"
    );
}

#[test]
fn settings_not_saved_notice_strings_are_stable() {
    assert_eq!(
        settings_notification_not_saved_notice("boom"),
        "Notification setting not saved: boom"
    );
    assert_eq!(
        settings_dht_mode_not_saved_notice("boom"),
        "DHT mode not saved: boom"
    );
    assert_eq!(
        settings_dht_addresses_not_saved_notice("boom"),
        "DHT addresses not saved: boom"
    );
    assert_eq!(
        settings_theme_not_saved_notice("boom"),
        "Theme not saved: boom"
    );
}

#[test]
fn network_peer_notice_strings_are_stable() {
    assert_eq!(
        network_peer_saved_notice(),
        "Network peer saved \u{2014} applies on the next node start"
    );
    assert_eq!(
        network_peer_not_saved_notice("boom"),
        "Network peer not saved: boom"
    );
    assert_eq!(
        network_peer_not_removed_notice("boom"),
        "Network peer not removed: boom"
    );
}

#[test]
fn location_share_failed_notice_strings_are_stable() {
    assert_eq!(
        location_settings_load_failed_notice("boom"),
        "Could not load location settings: boom"
    );
    assert_eq!(
        location_share_failed_notice("boom"),
        "Could not share location: boom"
    );
    assert_eq!(
        location_share_stop_failed_notice("boom"),
        "Could not stop sharing: boom"
    );
}

#[test]
fn friend_request_notice_strings_are_stable() {
    assert_eq!(
        friend_request_sent_notice("peer-1"),
        "Friend request sent to peer-1"
    );
    assert_eq!(
        friend_request_send_failed_notice("boom"),
        "Friend request failed: boom"
    );
}

#[test]
fn dial_and_lookup_notice_strings_are_stable() {
    assert_eq!(
        dialing_peer_notice("/ip4/1.2.3.4/tcp/4001"),
        "Dialing /ip4/1.2.3.4/tcp/4001\u{2026}"
    );
    assert_eq!(
        dial_peer_failed_notice("/ip4/1.2.3.4/tcp/4001", "boom"),
        "Could not dial /ip4/1.2.3.4/tcp/4001: boom"
    );
    assert_eq!(
        peer_lookup_started_notice("peer-1"),
        "Looking up peer-1\u{2026}"
    );
    assert_eq!(
        peer_lookup_failed_notice("boom"),
        "Peer lookup failed: boom"
    );
    assert_eq!(
        enter_peer_id_to_lookup_notice(),
        "Enter a peer ID to look up"
    );
}

#[test]
fn location_track_failed_notice_strings_are_stable() {
    assert_eq!(
        location_track_load_failed_notice("peer-1", "boom"),
        "Could not load location track for peer-1: boom"
    );
    assert_eq!(
        location_track_export_failed_notice("boom"),
        "Could not export location track: boom"
    );
}

#[test]
fn edited_marker_is_idempotent_and_strippable() {
    let line = "hello";
    let edited = with_edited_marker(line);
    assert_eq!(edited, "hello (edited)");
    assert_eq!(with_edited_marker(&edited), "hello (edited)");
    assert_eq!(without_edited_marker(&edited), "hello");
    assert_eq!(without_edited_marker(line), "hello");
    assert_eq!(with_edited_marker_if(true, line), "hello (edited)");
    assert_eq!(with_edited_marker_if(false, line), "hello");
    assert_eq!(
        with_edited_marker_if(true, "already (edited)"),
        "already (edited)"
    );
}
