//! Integration coverage for web dispatch no-param/pure helper methods.
//!
//! Kept as an integration test (not in-crate lib test) because FRB's
//! cdylib+rlib test link currently conflicts in `cargo test --lib`.

#![cfg(feature = "web")]

use p2p_app::web::methods;
use serde_json::json;

fn assert_dispatch_cases(cases: &[(&str, serde_json::Value, serde_json::Value)]) {
    for (method, params, expected) in cases {
        let actual = methods::dispatch(method, params.clone())
            .unwrap_or_else(|e| panic!("{method}({params}): {e}"));
        assert_eq!(&actual, expected, "method: {method}");
    }
}

fn placeholder_and_label_cases() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    let mut cases = placeholder_and_label_cases_a();
    cases.extend(placeholder_and_label_cases_a_tail());
    cases
}

#[allow(clippy::too_many_lines)]
fn placeholder_and_label_cases_a() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    vec![
        (
            "offlineLabel",
            json!(null),
            json!(p2p_app::fmt::offline_label()),
        ),
        (
            "noMessagesYetPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_messages_yet_placeholder()),
        ),
        (
            "serviceNotRunningPlaceholder",
            json!(null),
            json!(p2p_app::fmt::service_not_running_placeholder()),
        ),
        (
            "noDmMessagesPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_dm_messages_placeholder()),
        ),
        (
            "logsEmptyNotice",
            json!(null),
            json!(p2p_app::fmt::logs_empty_notice()),
        ),
        (
            "logsNothingToCopyNotice",
            json!(null),
            json!(p2p_app::fmt::logs_nothing_to_copy_notice()),
        ),
        (
            "noGroupMessagesPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_group_messages_placeholder()),
        ),
        (
            "noSharesYetPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_shares_yet_placeholder()),
        ),
        (
            "emptyGroupListPlaceholder",
            json!(null),
            json!(p2p_app::fmt::empty_group_list_placeholder()),
        ),
        (
            "noContactsYetPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_contacts_yet_placeholder()),
        ),
        (
            "noContactsMatchPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_contacts_match_placeholder()),
        ),
        (
            "noFriendsYetPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_friends_yet_placeholder()),
        ),
        (
            "noPendingFriendRequestsPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_pending_friend_requests_placeholder()),
        ),
        (
            "noDiscoveredPeersPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_discovered_peers_placeholder()),
        ),
        (
            "contactsEmptyPlaceholder",
            json!({"searchActive": false}),
            json!(p2p_app::fmt::contacts_empty_placeholder(false)),
        ),
        (
            "contactsEmptyPlaceholder",
            json!({"searchActive": true}),
            json!(p2p_app::fmt::contacts_empty_placeholder(true)),
        ),
        (
            "deleteMessageConfirmTitle",
            json!({"count": 1}),
            json!(p2p_app::fmt::delete_message_confirm_title(1)),
        ),
        (
            "deleteMessageConfirmTitle",
            json!({"count": 3}),
            json!(p2p_app::fmt::delete_message_confirm_title(3)),
        ),
        (
            "deleteMessageConfirmBody",
            json!(null),
            json!(p2p_app::fmt::delete_message_confirm_body()),
        ),
        (
            "deleteMessageConfirmButton",
            json!(null),
            json!(p2p_app::fmt::delete_message_confirm_button()),
        ),
        (
            "deleteMessageCancelButton",
            json!(null),
            json!(p2p_app::fmt::delete_message_cancel_button()),
        ),
        (
            "dmSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::dm_send_failed_notice("boom")),
        ),
        (
            "broadcastSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::broadcast_send_failed_notice("boom")),
        ),
        (
            "groupSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::group_send_failed_notice("boom")),
        ),
        (
            "groupInviteFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::group_invite_failed_notice("boom")),
        ),
        (
            "groupLeaveFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::group_leave_failed_notice("boom")),
        ),
        (
            "groupCreateFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::group_create_failed_notice("boom")),
        ),
        (
            "groupJoinedNotice",
            json!({"displayName": "Team"}),
            json!(p2p_app::fmt::group_joined_notice("Team")),
        ),
        (
            "messageEditFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::message_edit_failed_notice("boom")),
        ),
        (
            "messageDeleteFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::message_delete_failed_notice("boom")),
        ),
        (
            "messageDeleteSummaryNotice",
            json!({"deleted": 1, "failed": 2}),
            json!(p2p_app::api::message_delete_summary_notice(1, 2)),
        ),
        (
            "messagesCopiedNotice",
            json!({"count": 2}),
            json!(p2p_app::api::messages_copied_notice(2)),
        ),
        (
            "deviceIntroSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::device_intro_send_failed_notice("boom")),
        ),
        (
            "callStartFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::call_start_failed_notice("boom")),
        ),
        (
            "dmAttachmentSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::dm_attachment_send_failed_notice("boom")),
        ),
        (
            "broadcastAttachmentSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::broadcast_attachment_send_failed_notice(
                "boom"
            )),
        ),
        (
            "groupAttachmentSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::group_attachment_send_failed_notice("boom")),
        ),
        (
            "shareDeleteConfirmTitle",
            json!({"name": "Docs"}),
            json!(p2p_app::fmt::share_delete_confirm_title("Docs")),
        ),
        (
            "shareDeleteConfirmBody",
            json!(null),
            json!(p2p_app::fmt::share_delete_confirm_body()),
        ),
        (
            "shareDeletedNotice",
            json!({"name": "Docs"}),
            json!(p2p_app::fmt::share_deleted_notice("Docs")),
        ),
        (
            "shareDeleteFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_delete_failed_notice("boom")),
        ),
        (
            "shareInitialRevisionNoPreviousNotice",
            json!(null),
            json!(p2p_app::api::share_initial_revision_no_previous_notice()),
        ),
        (
            "shareManifestEmptyNotice",
            json!(null),
            json!(p2p_app::api::share_manifest_empty_notice()),
        ),
        (
            "shareRevisionSubmittedNotice",
            json!({"revision": 3}),
            json!(p2p_app::api::share_revision_submitted_notice(3)),
        ),
    ]
}

#[allow(clippy::too_many_lines)]
fn placeholder_and_label_cases_a_tail() -> Vec<(&'static str, serde_json::Value, serde_json::Value)>
{
    vec![
        (
            "shareManifestStaleForPublishNotice",
            json!({"shareId": "share-a"}),
            json!(p2p_app::api::share_manifest_stale_for_publish_notice(
                "share-a"
            )),
        ),
        (
            "shareManifestRefreshRequiredNotice",
            json!(null),
            json!(p2p_app::api::share_manifest_refresh_required_notice()),
        ),
        (
            "sharePublishPeerRequiredNotice",
            json!(null),
            json!(p2p_app::api::share_publish_peer_required_notice()),
        ),
        (
            "shareGrantSetFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::api::share_grant_set_failed_notice("boom")),
        ),
        (
            "shareGrantRevokeFailedNotice",
            json!({"userId": "u1", "error": "boom"}),
            json!(p2p_app::api::share_grant_revoke_failed_notice("u1", "boom")),
        ),
        (
            "sharePublishFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::api::share_publish_failed_notice("boom")),
        ),
        (
            "shareVisibilityChangeFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::api::share_visibility_change_failed_notice("boom")),
        ),
        (
            "shareCreatedNotice",
            json!({"name": "Docs"}),
            json!(p2p_app::fmt::share_created_notice("Docs")),
        ),
        (
            "shareCreateFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_create_failed_notice("boom")),
        ),
        (
            "shareBindFolderFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_bind_folder_failed_notice("boom")),
        ),
        (
            "shareBindFolderRequiredNotice",
            json!(null),
            json!(p2p_app::fmt::share_bind_folder_required_notice()),
        ),
        (
            "shareClearFolderFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_clear_folder_failed_notice("boom")),
        ),
        (
            "shareSnapshotFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_snapshot_failed_notice("boom")),
        ),
        (
            "shareAddFilesFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_add_files_failed_notice("boom")),
        ),
        (
            "sharePickFolderFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_pick_folder_failed_notice("boom")),
        ),
        (
            "sharePickFilesFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_pick_files_failed_notice("boom")),
        ),
        (
            "shareUploadNoBytesNotice",
            json!(null),
            json!(p2p_app::fmt::share_upload_no_bytes_notice()),
        ),
        (
            "shareUploadFileFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_upload_file_failed_notice("boom")),
        ),
        (
            "groupLeaveConfirmTitle",
            json!({"displayName": "Team"}),
            json!(p2p_app::fmt::group_leave_confirm_title("Team")),
        ),
        (
            "groupLeaveConfirmBody",
            json!(null),
            json!(p2p_app::fmt::group_leave_confirm_body()),
        ),
        (
            "groupLeaveConfirmButton",
            json!(null),
            json!(p2p_app::fmt::group_leave_confirm_button()),
        ),
        (
            "groupLeaveMenuLabel",
            json!(null),
            json!(p2p_app::fmt::group_leave_menu_label()),
        ),
        (
            "groupLeftNotice",
            json!({"displayName": "Team"}),
            json!(p2p_app::fmt::group_left_notice("Team")),
        ),
        (
            "friendRequestsSectionLabel",
            json!({"count": 2}),
            json!(p2p_app::fmt::friend_requests_section_label(2)),
        ),
        (
            "friendsSectionLabel",
            json!({"count": 3}),
            json!(p2p_app::fmt::friends_section_label(3)),
        ),
        (
            "discoveredPeersSectionLabel",
            json!({"count": 1}),
            json!(p2p_app::fmt::discovered_peers_section_label(1)),
        ),
        (
            "noShareManifestPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_share_manifest_placeholder()),
        ),
        (
            "shareManifestEmptyPlaceholder",
            json!(null),
            json!(p2p_app::fmt::share_manifest_empty_placeholder()),
        ),
        (
            "noShareGrantsPlaceholder",
            json!(null),
            json!(p2p_app::fmt::no_share_grants_placeholder()),
        ),
        (
            "shareNetworkNoPeersPlaceholder",
            json!(null),
            json!(p2p_app::fmt::share_network_no_peers_placeholder()),
        ),
        (
            "shareDiscoveryNoPeersPlaceholder",
            json!(null),
            json!(p2p_app::fmt::share_discovery_no_peers_placeholder()),
        ),
        (
            "shareDiscoveryNoOffersPlaceholder",
            json!(null),
            json!(p2p_app::fmt::share_discovery_no_offers_placeholder()),
        ),
        (
            "shareLocalRootNotBound",
            json!(null),
            json!(p2p_app::fmt::share_local_root_not_bound()),
        ),
        (
            "emptySharesHintNeutral",
            json!({"hasDiscoveredOffers": true}),
            json!(p2p_app::fmt::empty_shares_hint_neutral(true)),
        ),
        (
            "shareLastEventLabel",
            json!({"notice": "share updated"}),
            json!("Last event: share updated"),
        ),
        (
            "shareVisibilityNotice",
            json!({"kind": "public", "publicWrite": false}),
            json!(p2p_app::fmt::share_visibility_notice("public", false)),
        ),
        (
            "shareRenameSubmittedNotice",
            json!({"oldPath": "a.txt", "newPath": "b.txt", "peerId": "peer-1"}),
            json!(p2p_app::fmt::share_rename_submitted_notice(
                "a.txt", "b.txt", "peer-1"
            )),
        ),
        (
            "shareSnapshotSubmittedNotice",
            json!({"revision": 3, "peerId": "peer-1"}),
            json!(p2p_app::fmt::share_snapshot_submitted_notice(3, "peer-1")),
        ),
    ]
}

fn placeholder_and_label_cases_a2() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    vec![
        (
            "shareDeletionSubmittedNotice",
            json!({"count": 2, "peerId": "peer-1"}),
            json!(p2p_app::fmt::share_deletion_submitted_notice(2, "peer-1")),
        ),
        (
            "shareManifestRequestedNotice",
            json!({"peerId": "peer-1"}),
            json!(p2p_app::fmt::share_manifest_requested_notice("peer-1")),
        ),
        (
            "shareManifestRequestFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_manifest_request_failed_notice("boom")),
        ),
        (
            "shareReadvertisedNotice",
            json!({"peerId": "peer-1"}),
            json!(p2p_app::fmt::share_readvertised_notice("peer-1")),
        ),
        (
            "shareReadvertiseFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_readvertise_failed_notice("boom")),
        ),
        (
            "shareOfferBuildFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_offer_build_failed_notice("boom")),
        ),
        (
            "shareDiscoveryRequestedNotice",
            json!({"peerId": "peer-1"}),
            json!(p2p_app::fmt::share_discovery_requested_notice("peer-1")),
        ),
        (
            "shareDiscoveryRequestFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_discovery_request_failed_notice("boom")),
        ),
    ]
}

fn placeholder_and_label_cases_b() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    vec![
        (
            "shareDiscoveredAddedNotice",
            json!({"name": "Docs", "peerId": "peer-1"}),
            json!(p2p_app::fmt::share_discovered_added_notice(
                "Docs", "peer-1"
            )),
        ),
        (
            "shareDiscoveredAddFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::share_discovered_add_failed_notice("boom")),
        ),
    ]
}

fn share_and_invite_notice_cases() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    vec![
        (
            "directInviteGenerateFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::direct_invite_generate_failed_notice("boom")),
        ),
        (
            "directInviteCopiedNotice",
            serde_json::Value::Null,
            json!(p2p_app::fmt::direct_invite_copied_notice()),
        ),
        (
            "directInviteNotAcceptedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::direct_invite_not_accepted_notice("boom")),
        ),
        (
            "locationTrackLoadFailedNotice",
            json!({"peerId": "peer-1", "error": "boom"}),
            json!(p2p_app::fmt::location_track_load_failed_notice(
                "peer-1", "boom"
            )),
        ),
        (
            "locationTrackExportFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::location_track_export_failed_notice("boom")),
        ),
        (
            "settingsNotificationNotSavedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::settings_notification_not_saved_notice("boom")),
        ),
        (
            "settingsDhtModeNotSavedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::settings_dht_mode_not_saved_notice("boom")),
        ),
        (
            "settingsDhtAddressesNotSavedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::settings_dht_addresses_not_saved_notice(
                "boom"
            )),
        ),
        (
            "settingsThemeNotSavedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::settings_theme_not_saved_notice("boom")),
        ),
        (
            "networkPeerSavedNotice",
            json!({}),
            json!(p2p_app::fmt::network_peer_saved_notice()),
        ),
        (
            "networkPeerNotSavedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::network_peer_not_saved_notice("boom")),
        ),
        (
            "networkPeerNotRemovedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::network_peer_not_removed_notice("boom")),
        ),
        (
            "dialingPeerNotice",
            json!({"address": "/ip4/1.2.3.4/tcp/4001"}),
            json!(p2p_app::fmt::dialing_peer_notice("/ip4/1.2.3.4/tcp/4001")),
        ),
        (
            "dialPeerFailedNotice",
            json!({"address": "/ip4/1.2.3.4/tcp/4001", "error": "boom"}),
            json!(p2p_app::fmt::dial_peer_failed_notice(
                "/ip4/1.2.3.4/tcp/4001",
                "boom"
            )),
        ),
        (
            "peerLookupStartedNotice",
            json!({"peerId": "peer-1"}),
            json!(p2p_app::fmt::peer_lookup_started_notice("peer-1")),
        ),
    ]
}

fn share_and_invite_notice_cases_b() -> Vec<(&'static str, serde_json::Value, serde_json::Value)> {
    vec![
        (
            "peerLookupFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::peer_lookup_failed_notice("boom")),
        ),
        (
            "enterPeerIdToLookupNotice",
            json!({}),
            json!(p2p_app::fmt::enter_peer_id_to_lookup_notice()),
        ),
        (
            "locationSettingsLoadFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::location_settings_load_failed_notice("boom")),
        ),
        (
            "locationShareFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::location_share_failed_notice("boom")),
        ),
        (
            "locationShareStopFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::location_share_stop_failed_notice("boom")),
        ),
        (
            "friendRequestSentNotice",
            json!({"peerId": "peer-1"}),
            json!(p2p_app::fmt::friend_request_sent_notice("peer-1")),
        ),
        (
            "friendRequestSendFailedNotice",
            json!({"error": "boom"}),
            json!(p2p_app::fmt::friend_request_send_failed_notice("boom")),
        ),
        (
            "shareRenamePeerRequiredNotice",
            json!({}),
            json!(p2p_app::fmt::share_rename_peer_required_notice()),
        ),
        (
            "networkSizeLabel",
            json!({"peerCount": 5}),
            json!(p2p_app::api::network_size_label(5)),
        ),
        (
            "validateNickname",
            json!({"name": "Alice"}),
            json!(p2p_app::api::validate_nickname("Alice")),
        ),
    ]
}

#[test]
fn dispatches_placeholder_and_label_methods() {
    assert_dispatch_cases(&placeholder_and_label_cases());
    assert_dispatch_cases(&placeholder_and_label_cases_a2());
    assert_dispatch_cases(&placeholder_and_label_cases_b());
}

#[test]
fn dispatches_share_and_direct_invite_notice_methods() {
    assert_dispatch_cases(&share_and_invite_notice_cases());
    assert_dispatch_cases(&share_and_invite_notice_cases_b());
}

#[test]
fn dispatches_call_method_param_validation() {
    // Parse happens before any node/db action, so this proves routing reaches
    // the calls dispatcher without requiring a running node.
    let err = methods::dispatch("startCall", json!({}))
        .expect_err("missing peerId should fail param parse");
    assert!(err.contains("invalid params"), "{err}");
}

#[test]
fn dispatches_ui_helper_methods() {
    let actual = methods::dispatch("editedMarker", json!(null)).expect("editedMarker");
    assert_eq!(actual, json!(p2p_app::mobile_api::edited_marker()));
}

#[test]
fn dispatches_network_and_blocklist_param_validation() {
    // Parse happens before DB/action, proving routing reaches the split dispatchers.
    for method in ["addNetworkPeer", "isPeerBlocked", "circuitListenAddrs"] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_share_owner_param_validation() {
    let err =
        methods::dispatch("isShareOwner", json!({})).expect_err("missing params should fail parse");
    assert!(err.contains("invalid params"), "{err}");
}

#[test]
fn dispatches_node_state_param_validation() {
    // Parse happens before DB/action, proving routing reaches the split dispatcher.
    let err = methods::dispatch("getPeerQuality", json!({}))
        .expect_err("missing peerId should fail parse");
    assert!(err.contains("invalid params"), "{err}");
}

#[test]
fn dispatches_contacts_param_validation() {
    // Parse happens before DB/action, proving routing reaches the split dispatcher.
    let err = methods::dispatch("filterContacts", json!({}))
        .expect_err("missing params should fail parse");
    assert!(err.contains("invalid params"), "{err}");
}

#[test]
fn dispatches_filter_contacts_behavior() {
    let actual = methods::dispatch(
        "filterContacts",
        json!({
            "contacts": [
                {
                    "contactId": "alice-id",
                    "contactDisplayName": "Alice",
                    "devicePeerIds": ["peer-1"],
                    "deviceDisplayNames": ["Laptop"]
                },
                {
                    "contactId": "bob-id",
                    "contactDisplayName": "Bob",
                    "devicePeerIds": ["peer-2"],
                    "deviceDisplayNames": ["Desk"]
                }
            ],
            "query": "PEER-2"
        }),
    )
    .expect("filterContacts");
    let rows = actual.as_array().expect("array");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["contactId"], json!("bob-id"));

    let all = methods::dispatch(
        "filterContacts",
        json!({
            "contacts": [
                {
                    "contactId": "alice-id",
                    "contactDisplayName": "Alice",
                    "devicePeerIds": ["peer-1"],
                    "deviceDisplayNames": ["Laptop"]
                },
                {
                    "contactId": "bob-id",
                    "contactDisplayName": "Bob",
                    "devicePeerIds": ["peer-2"],
                    "deviceDisplayNames": ["Desk"]
                }
            ],
            "query": "   "
        }),
    )
    .expect("filterContacts empty");
    assert_eq!(all.as_array().expect("array").len(), 2);
}

#[test]
fn dispatches_sort_contacts_behavior() {
    let actual = methods::dispatch(
        "sortContacts",
        json!({
            "contacts": [
                {"contactId":"b","displayName":"Bob","lastSeen":"2026-01-01 00:00:01","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0},
                {"contactId":"a","displayName":"Alice","lastSeen":"2026-01-01 00:00:02","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0}
            ],
            "sortColumn": 0,
            "ascending": true
        }),
    )
    .expect("sortContacts");
    let rows = actual.as_array().expect("array");
    assert_eq!(rows[0]["contactId"], json!("a"));
    assert_eq!(rows[1]["contactId"], json!("b"));

    let desc = methods::dispatch(
        "sortContacts",
        json!({
            "contacts": [
                {"contactId":"b","displayName":"Bob","lastSeen":"2026-01-01 00:00:01","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0},
                {"contactId":"a","displayName":"Alice","lastSeen":"2026-01-01 00:00:02","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0}
            ],
            "sortColumn": 0,
            "ascending": false
        }),
    )
    .expect("sortContacts desc");
    let desc_rows = desc.as_array().expect("array");
    assert_eq!(desc_rows[0]["contactId"], json!("b"));
    assert_eq!(desc_rows[1]["contactId"], json!("a"));
}

#[test]
fn dispatches_direct_invite_param_validation() {
    // Parse happens before DB/action, proving routing reaches the split node_state dispatcher.
    for method in ["generateDirectInvite", "acceptDirectInvite"] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_share_manifest_revision_param_validation() {
    // Parse happens before DB/action, proving routing reaches the share dispatcher.
    for method in [
        "reviseShareManifestForDeletion",
        "reviseShareManifestForRename",
    ] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_chat_interaction_param_validation() {
    // Parse happens before node/db action, proving routing reaches the messages dispatcher.
    for method in ["sendTyping", "toggleReaction", "validateEmoji"] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_share_file_add_param_validation() {
    // Parse happens before DB/action, proving routing reaches the share dispatcher.
    for method in ["addFilesToShare", "addUploadedFileToShare"] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_name_origin() {
    let actual = methods::dispatch(
        "nameOrigin",
        json!({"localNickname": "Alice", "receivedNickname": "Bob"}),
    )
    .expect("nameOrigin");
    assert_eq!(
        actual,
        json!(p2p_app::mobile_api::name_origin(
            Some("Alice".to_string()),
            Some("Bob".to_string())
        ))
    );
}

#[test]
fn dispatches_is_at_bottom() {
    let actual = methods::dispatch(
        "isAtBottom",
        json!({"scrollOffset": 100, "total": 120, "visible": 20}),
    )
    .expect("isAtBottom");
    assert_eq!(actual, json!(true));
}

#[test]
fn dispatches_format_clipboard_message() {
    let actual = methods::dispatch(
        "formatClipboardMessage",
        json!({
            "senderNickname": "Alice",
            "peerId": "peer-1",
            "isOwn": false,
            "content": "hello",
            "edited": true,
            "timestamp": "2026-01-02 03:04",
            "reply": null,
            "attachmentName": null,
            "attachmentSize": null
        }),
    )
    .expect("formatClipboardMessage");
    let expected = p2p_app::mobile_api::format_clipboard_message(
        p2p_app::mobile_api::FormatClipboardMessageParams {
            sender_nickname: Some("Alice".to_string()),
            peer_id: Some("peer-1".to_string()),
            is_own: false,
            content: "hello".to_string(),
            edited: true,
            timestamp: "2026-01-02 03:04".to_string(),
            reply: None,
            attachment_name: None,
            attachment_size: None,
        },
    );
    assert_eq!(actual, json!(expected));
}

#[test]
fn dispatches_friend_request_param_validation() {
    // Parse happens before DB/action, proving routing reaches the identity dispatcher.
    for method in ["sendFriendRequest", "respondFriendRequest"] {
        let err =
            methods::dispatch(method, json!({})).expect_err("missing params should fail parse");
        assert!(err.contains("invalid params"), "{method}: {err}");
    }
}

#[test]
fn dispatches_format_time_hhmm() {
    let actual = methods::dispatch("formatTimeHhmm", json!({"dt": "2026-01-02 03:04:05"}))
        .expect("formatTimeHhmm");
    assert_eq!(actual, json!("03:04"));
}

#[test]
fn dispatches_message_sender_label() {
    let actual = methods::dispatch(
        "messageSenderLabel",
        json!({"senderNickname":"Alice","peerId":"peer-1","isOwn":false}),
    )
    .expect("messageSenderLabel");
    assert_eq!(actual, json!("Alice"));
}

#[test]
fn dispatches_quoted_header() {
    let actual = methods::dispatch(
        "quotedHeader",
        json!({"reply":{"msgId":"m1","sender":"Alice","preview":"hello"}}),
    )
    .expect("quotedHeader");
    assert_eq!(actual, json!("↳ Alice: hello"));
}

#[test]
fn dispatches_sort_peer_ids() {
    let actual =
        methods::dispatch("sortPeerIds", json!({"peerIds":["b","a"]})).expect("sortPeerIds");
    assert_eq!(actual, json!(["a", "b"]));
}

#[test]
fn dispatches_sort_devices() {
    let actual = methods::dispatch("sortDevices", json!({"devices":[]})).expect("sortDevices");
    assert_eq!(actual, json!([]));
}

#[test]
fn dispatches_sort_contacts() {
    let actual = methods::dispatch(
        "sortContacts",
        json!({
            "contacts": [
                {"contactId":"b","displayName":"Bob","lastSeen":"2026-01-01 00:00:01","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0},
                {"contactId":"a","displayName":"Alice","lastSeen":"2026-01-01 00:00:02","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0}
            ],
            "sortColumn": 0,
            "ascending": true
        }),
    ).expect("sortContacts");
    let ids: Vec<String> = actual
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["contactId"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, vec!["a", "b"]);
}

#[test]
fn dispatches_filter_contacts() {
    let actual = methods::dispatch(
        "filterContacts",
        json!({
            "contacts":[
                {"contactId":"a","contactDisplayName":"Alice","devicePeerIds":["p1"],"deviceDisplayNames":["Alice Phone"]},
                {"contactId":"b","contactDisplayName":"Bob","devicePeerIds":["p2"],"deviceDisplayNames":["Bob Laptop"]}
            ],
            "query":"alice"
        }),
    ).expect("filterContacts");
    let ids: Vec<String> = actual
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["contactId"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, vec!["a"]);
}

#[test]
fn dispatches_network_size_label() {
    let actual =
        methods::dispatch("networkSizeLabel", json!({"peerCount": 4})).expect("networkSizeLabel");
    assert_eq!(actual, json!("Medium"));
}

#[test]
fn dispatches_validate_emoji() {
    let ok = methods::dispatch("validateEmoji", json!({"emoji":"👍"})).expect("validateEmoji");
    assert_eq!(ok, json!(true));
}

#[test]
fn dispatches_short_id_tail() {
    let actual = methods::dispatch("shortIdTail", json!({"id":"0123456789abcdef","max":4}))
        .expect("shortIdTail");
    assert_eq!(actual, json!("cdef"));
}

#[test]
fn dispatches_format_logs_for_copy() {
    let actual = methods::dispatch("formatLogsForCopy", json!({"logs":["a","b"]}))
        .expect("formatLogsForCopy");
    assert_eq!(actual, json!("a\nb"));
}

#[test]
fn dispatches_quick_reactions() {
    let actual = methods::dispatch("quickReactions", json!({})).expect("quickReactions");
    let arr = actual.as_array().expect("array");
    let empty: &[serde_json::Value] = &[];
    assert_ne!(arr.as_slice(), empty);
}

#[test]
fn dispatches_network_size_label_negative() {
    let actual =
        methods::dispatch("networkSizeLabel", json!({"peerCount": -1})).expect("networkSizeLabel");
    assert_eq!(actual, json!("Large"));
}

#[test]
fn dispatches_name_origin_received_only() {
    let actual = methods::dispatch(
        "nameOrigin",
        json!({"localNickname": null, "receivedNickname": "Bob"}),
    )
    .expect("nameOrigin");
    assert_eq!(actual["label"], json!("Received nickname"));
}

#[test]
fn dispatches_name_origin_generated() {
    let actual = methods::dispatch(
        "nameOrigin",
        json!({"localNickname": null, "receivedNickname": null}),
    )
    .expect("nameOrigin");
    assert_eq!(actual["label"], json!("Generated petname"));
}

#[test]
fn dispatches_sort_contacts_descending() {
    let actual = methods::dispatch(
        "sortContacts",
        json!({
            "contacts": [
                {"contactId":"a","displayName":"Alice","lastSeen":"2026-01-01 00:00:02","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0},
                {"contactId":"b","displayName":"Bob","lastSeen":"2026-01-01 00:00:01","firstSeen":"2026-01-01 00:00:00","dmCount":0,"broadcastSentToPeer":0}
            ],
            "sortColumn": 0,
            "ascending": false
        }),
    ).expect("sortContacts");
    let ids: Vec<String> = actual
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["contactId"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, vec!["b", "a"]);
}

#[test]
fn dispatches_name_origin_local_only() {
    let actual = methods::dispatch(
        "nameOrigin",
        json!({"localNickname": "Alice", "receivedNickname": null}),
    )
    .expect("nameOrigin");
    assert_eq!(actual["label"], json!("Local nickname"));
}

#[test]
fn dispatches_reply_draft() {
    let actual = methods::dispatch(
        "replyDraft",
        json!({"msgId":"m1","senderNickname":"Alice","peerId":"peer-1","content":"hello","attachment":null}),
    )
    .expect("replyDraft");
    assert_eq!(actual["msgId"], json!("m1"));
    assert_eq!(actual["sender"], json!("Alice"));
}

#[test]
fn dispatches_location_track_url_empty() {
    let actual =
        methods::dispatch("locationTrackUrl", json!({"points":[]})).expect("locationTrackUrl");
    assert!(actual.is_null() || actual.as_str().unwrap_or("").is_empty() || actual.is_string());
}

#[test]
fn dispatches_sort_devices_tiebreak() {
    let actual = methods::dispatch("sortDevices", json!({"devices":[
        {"claimId":"c1","userId":"u","peerId":"a","displayName":"A","devicePubkey":[1],"boundAt":"2026-01-02 00:00:00"},
        {"claimId":"c2","userId":"u","peerId":"a","displayName":"A","devicePubkey":[2],"boundAt":"2026-01-01 00:00:00"}
    ]})).expect("sortDevices");
    let bound_ats: Vec<String> = actual
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["boundAt"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        bound_ats,
        vec!["2026-01-01 00:00:00", "2026-01-02 00:00:00"]
    );
}

#[test]
fn dispatches_empty_shares_hint_neutral_false() {
    let actual = methods::dispatch(
        "emptySharesHintNeutral",
        json!({"hasDiscoveredOffers": false}),
    )
    .expect("emptySharesHintNeutral");
    assert_eq!(
        actual,
        json!(p2p_app::fmt::empty_shares_hint_neutral(false))
    );
}

#[test]
fn dispatches_validate_nickname_rejects_blank() {
    let actual =
        methods::dispatch("validateNickname", json!({"name":"   "})).expect("validateNickname");
    assert_eq!(actual, json!(false));
}

#[test]
fn dispatches_validate_emoji_rejects_empty() {
    let actual = methods::dispatch("validateEmoji", json!({"emoji":""})).expect("validateEmoji");
    assert_eq!(actual, json!(false));
}

#[test]
fn dispatches_unread_count_label() {
    let actual =
        methods::dispatch("unreadCountLabel", json!({"count": 2})).expect("unreadCountLabel");
    assert_eq!(actual, json!("2 new messages"));
    let none =
        methods::dispatch("unreadCountLabel", json!({"count": 0})).expect("unreadCountLabel zero");
    assert_eq!(none, json!(null));
}

#[test]
fn dispatches_name_origin_behavior() {
    let actual = methods::dispatch(
        "nameOrigin",
        json!({"localNickname":"Alice","receivedNickname":"Bob"}),
    )
    .expect("nameOrigin");
    assert_eq!(actual["label"], json!("Local nickname"));
    assert_eq!(
        actual["detail"],
        json!("You set this nickname for the peer.")
    );

    let received = methods::dispatch(
        "nameOrigin",
        json!({"localNickname":null,"receivedNickname":"Bob"}),
    )
    .expect("nameOrigin received");
    assert_eq!(received["label"], json!("Received nickname"));
    assert_eq!(
        received["detail"],
        json!("Announced by the peer. (Receipt time is not tracked.)")
    );
}

#[test]
fn dispatches_delete_message_confirm_strings() {
    let title = methods::dispatch("deleteMessageConfirmTitle", json!({"count": 1})).expect("title");
    assert_eq!(title, json!("Delete message?"));
    let title_many =
        methods::dispatch("deleteMessageConfirmTitle", json!({"count": 2})).expect("title many");
    assert_eq!(title_many, json!("Delete 2 messages?"));
    let body = methods::dispatch("deleteMessageConfirmBody", json!({})).expect("body");
    assert_eq!(
        body,
        json!(
            "This hides the message only on this device. Other people keep their copies; no retraction is sent."
        )
    );
    let del = methods::dispatch("deleteMessageConfirmButton", json!({})).expect("delete");
    assert_eq!(del, json!("Delete"));
    let cancel = methods::dispatch("deleteMessageCancelButton", json!({})).expect("cancel");
    assert_eq!(cancel, json!("Cancel"));
}

#[test]
fn dispatches_quoted_header_behavior() {
    let actual = methods::dispatch(
        "quotedHeader",
        json!({"reply":{"msgId":"m1","sender":"Alice","preview":"hello"}}),
    )
    .expect("quotedHeader");
    assert_eq!(actual, json!("↳ Alice: hello"));
}

#[test]
fn dispatches_message_sender_label_behavior() {
    let actual = methods::dispatch(
        "messageSenderLabel",
        json!({"senderNickname":"Alice","peerId":"peer-1","isOwn":false}),
    )
    .expect("messageSenderLabel");
    assert_eq!(actual, json!("Alice"));

    let own = methods::dispatch(
        "messageSenderLabel",
        json!({"senderNickname":null,"peerId":"peer-1","isOwn":true}),
    )
    .expect("messageSenderLabel own");
    assert_eq!(own, json!("Me"));

    let unknown = methods::dispatch(
        "messageSenderLabel",
        json!({"senderNickname":null,"peerId":"0123456789abcdef","isOwn":false}),
    )
    .expect("messageSenderLabel fallback");
    assert_eq!(unknown, json!("89abcdef"));
}

#[test]
fn dispatches_validate_emoji_behavior() {
    let ok = methods::dispatch("validateEmoji", json!({"emoji":"👍"})).expect("validateEmoji ok");
    assert_eq!(ok, json!(true));
    let bad = methods::dispatch("validateEmoji", json!({"emoji":""})).expect("validateEmoji empty");
    assert_eq!(bad, json!(false));
}

#[test]
fn dispatches_dht_mode_subtitle_behavior() {
    let actual =
        methods::dispatch("dhtModeSubtitle", json!({"mode":"off"})).expect("dhtModeSubtitle");
    assert!(actual.as_str().unwrap_or_default().contains("disable DHT"));

    let mixed = methods::dispatch("dhtModeSubtitle", json!({"mode":" OFF "}))
        .expect("dhtModeSubtitle mixed case");
    assert!(mixed.as_str().unwrap_or_default().contains("disable DHT"));

    let unknown = methods::dispatch("dhtModeSubtitle", json!({"mode":"unexpected"}))
        .expect("dhtModeSubtitle unknown");
    assert_eq!(
        unknown,
        json!(p2p_app::fmt::dht_mode_subtitle("unexpected"))
    );
}

#[test]
fn dispatches_dht_mode_label_behavior() {
    let actual = methods::dispatch("dhtModeLabel", json!({"mode":"off"})).expect("dhtModeLabel");
    assert_eq!(actual, json!("Off"));
    let mixed =
        methods::dispatch("dhtModeLabel", json!({"mode":" private "})).expect("dhtModeLabel mixed");
    assert_eq!(mixed, json!("Private"));
    let unknown = methods::dispatch("dhtModeLabel", json!({"mode":"unexpected"}))
        .expect("dhtModeLabel unknown");
    assert_eq!(unknown, json!("Public"));
}

#[test]
fn dispatches_format_logs_for_copy_behavior() {
    let actual = methods::dispatch("formatLogsForCopy", json!({"logs":["a","b"]}))
        .expect("formatLogsForCopy");
    assert_eq!(actual, json!("a\nb"));
}

#[test]
fn dispatches_format_time_hhmm_behavior() {
    let actual = methods::dispatch("formatTimeHhmm", json!({"dt":"2026-01-02 03:04:05"}))
        .expect("formatTimeHhmm");
    assert_eq!(actual, json!("03:04"));
    let fallback =
        methods::dispatch("formatTimeHhmm", json!({"dt":"bad"})).expect("formatTimeHhmm bad");
    assert!(fallback.is_string());
    assert_ne!(fallback.as_str().unwrap_or_default(), "");
}

#[test]
fn dispatches_edited_marker() {
    let actual = methods::dispatch("editedMarker", json!(null)).expect("editedMarker");
    assert_eq!(actual, json!("(edited)"));
}

#[test]
fn dispatches_is_at_bottom_behavior() {
    let actual = methods::dispatch(
        "isAtBottom",
        json!({"scrollOffset": 9, "total": 10, "visible": 1}),
    )
    .expect("isAtBottom");
    assert_eq!(actual, json!(true));
}

#[test]
fn dispatches_preview_line_behavior() {
    let actual =
        methods::dispatch("previewLine", json!({"value":"hello\n  world"})).expect("previewLine");
    assert_eq!(actual, json!("hello world"));
}

#[test]
fn dispatches_short_id_tail_behavior() {
    let actual = methods::dispatch("shortIdTail", json!({"id":"0123456789abcdef","max":8}))
        .expect("shortIdTail");
    assert_eq!(actual, json!("89abcdef"));
}

#[test]
fn dispatches_first_run_setup_notice() {
    let actual =
        methods::dispatch("firstRunSetupNotice", json!(null)).expect("firstRunSetupNotice");
    assert_eq!(actual, json!(p2p_app::fmt::first_run_setup_notice()));
}

#[test]
fn dispatches_chat_topic() {
    let actual = methods::dispatch("chatTopic", json!(null)).expect("chatTopic");
    assert_eq!(actual, json!(p2p_app::CHAT_TOPIC));
}

#[test]
fn dispatches_peer_display_name_or_short_param_validation() {
    let err = methods::dispatch("peerDisplayNameOrShort", json!({}))
        .expect_err("missing params should fail parse");
    assert!(err.contains("invalid params:"), "{err}");
}

#[test]
fn dispatches_select_connected_peer() {
    let actual = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": ["peer-b", "peer-a"], "preferred": "peer-b"}),
    )
    .expect("selectConnectedPeer");
    assert_eq!(actual, json!("peer-b"));

    let fallback = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": ["peer-b", "peer-a"], "preferred": "missing"}),
    )
    .expect("selectConnectedPeer fallback");
    assert_eq!(fallback, json!("peer-a"));

    let no_preference = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": ["peer-b", "peer-a"], "preferred": null}),
    )
    .expect("selectConnectedPeer no preference");
    assert_eq!(no_preference, json!("peer-a"));

    let none = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": [], "preferred": "peer-a"}),
    )
    .expect("selectConnectedPeer empty");
    assert_eq!(none, json!(null));

    let after_join = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": ["peer-c", "peer-a", "peer-b"], "preferred": "peer-b"}),
    )
    .expect("selectConnectedPeer keeps preferred after join");
    assert_eq!(after_join, json!("peer-b"));

    let after_disconnect = methods::dispatch(
        "selectConnectedPeer",
        json!({"peerIds": ["peer-c", "peer-a"], "preferred": "peer-b"}),
    )
    .expect("selectConnectedPeer falls back after disconnect");
    assert_eq!(after_disconnect, json!("peer-a"));
}

#[test]
fn dispatches_canonical_peer_ids() {
    let actual = methods::dispatch(
        "canonicalPeerIds",
        json!({"peerIds": ["peer-b", "peer-a", "peer-b"]}),
    )
    .expect("canonicalPeerIds");
    assert_eq!(actual, json!(["peer-a", "peer-b"]));
}
