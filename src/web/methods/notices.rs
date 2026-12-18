//! Notice/placeholder string dispatch, split out of [`super`].

use super::super::params::parse;
use super::ok;
use crate::api;
use serde_json::Value;

fn error_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        error: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.error))
}

fn name_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.name))
}

fn display_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        display_name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.display_name))
}

pub(super) fn is_notice_method(method: &str) -> bool {
    is_placeholder_notice(method)
        || matches!(
            method,
            "groupCreateFailedNotice"
                | "groupJoinedNotice"
                | "groupInviteFailedNotice"
                | "directInviteGenerateFailedNotice"
                | "directInviteCopiedNotice"
                | "directInviteNotAcceptedNotice"
                | "locationTrackLoadFailedNotice"
                | "locationTrackExportFailedNotice"
                | "settingsNotificationNotSavedNotice"
                | "settingsDhtModeNotSavedNotice"
                | "settingsDhtAddressesNotSavedNotice"
                | "settingsThemeNotSavedNotice"
                | "networkPeerSavedNotice"
                | "networkPeerNotSavedNotice"
                | "networkPeerNotRemovedNotice"
                | "dialingPeerNotice"
                | "dialPeerFailedNotice"
                | "peerLookupStartedNotice"
                | "peerLookupFailedNotice"
                | "enterPeerIdToLookupNotice"
                | "locationSettingsLoadFailedNotice"
                | "locationShareFailedNotice"
                | "locationShareStopFailedNotice"
                | "friendRequestSentNotice"
                | "friendRequestSendFailedNotice"
                | "groupLeftNotice"
                | "groupLeaveFailedNotice"
                | "messagesCopiedNotice"
                | "dmSendFailedNotice"
                | "groupSendFailedNotice"
                | "groupAttachmentSendFailedNotice"
                | "dmAttachmentSendFailedNotice"
                | "broadcastSendFailedNotice"
                | "broadcastAttachmentSendFailedNotice"
                | "callStartFailedNotice"
                | "deviceIntroSendFailedNotice"
                | "messageEditFailedNotice"
                | "messageDeleteFailedNotice"
                | "messageDeleteSummaryNotice"
                | "deleteMessageConfirmTitle"
                | "deleteMessageConfirmBody"
                | "deleteMessageConfirmButton"
                | "shareDeleteFailedNotice"
                | "shareDeletedNotice"
                | "shareCreateFailedNotice"
                | "shareCreatedNotice"
                | "shareBindFolderFailedNotice"
                | "shareClearFolderFailedNotice"
                | "shareSnapshotFailedNotice"
                | "shareAddFilesFailedNotice"
                | "shareBindFolderRequiredNotice"
                | "shareUploadNoBytesNotice"
                | "sharePickFolderFailedNotice"
                | "sharePickFilesFailedNotice"
                | "shareUploadFileFailedNotice"
                | "sharePublishFailedNotice"
                | "shareInitialRevisionNoPreviousNotice"
                | "shareManifestRefreshRequiredNotice"
                | "sharePublishPeerRequiredNotice"
                | "shareRenamePeerRequiredNotice"
                | "shareManifestStaleForPublishNotice"
                | "shareManifestEmptyNotice"
                | "shareRevisionSubmittedNotice"
                | "sharePublishSelectFilesHint"
                | "shareVisibilityNotice"
                | "shareRenameSubmittedNotice"
                | "shareSnapshotSubmittedNotice"
                | "shareDeletionSubmittedNotice"
                | "shareManifestRequestedNotice"
                | "shareManifestRequestFailedNotice"
                | "shareReadvertisedNotice"
                | "shareReadvertiseFailedNotice"
                | "shareOfferBuildFailedNotice"
                | "shareDiscoveryRequestedNotice"
                | "shareDiscoveryRequestFailedNotice"
                | "shareDiscoveredAddedNotice"
                | "shareDiscoveredAddFailedNotice"
                | "shareVisibilityChangeFailedNotice"
                | "shareGrantSetFailedNotice"
                | "shareGrantRevokeFailedNotice"
        )
}
fn peer_action_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "dialingPeerNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
            }
            let p: P = parse(params)?;
            ok(api::dialing_peer_notice(&p.address))
        }
        "dialPeerFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                address: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::dial_peer_failed_notice(&p.address, &p.error))
        }
        "peerLookupStartedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::peer_lookup_started_notice(&p.peer_id))
        }
        "peerLookupFailedNotice" => error_notice(params, api::peer_lookup_failed_notice),
        "enterPeerIdToLookupNotice" => ok(api::enter_peer_id_to_lookup_notice()),
        "locationSettingsLoadFailedNotice" => {
            error_notice(params, api::location_settings_load_failed_notice)
        }
        "locationShareFailedNotice" => error_notice(params, api::location_share_failed_notice),
        "locationShareStopFailedNotice" => {
            error_notice(params, api::location_share_stop_failed_notice)
        }
        "friendRequestSentNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::friend_request_sent_notice(&p.peer_id))
        }
        "friendRequestSendFailedNotice" => {
            error_notice(params, api::friend_request_send_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

fn settings_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "networkPeerSavedNotice" => ok(api::network_peer_saved_notice()),
        "settingsNotificationNotSavedNotice" => {
            error_notice(params, api::settings_notification_not_saved_notice)
        }
        "settingsDhtModeNotSavedNotice" => {
            error_notice(params, api::settings_dht_mode_not_saved_notice)
        }
        "settingsDhtAddressesNotSavedNotice" => {
            error_notice(params, api::settings_dht_addresses_not_saved_notice)
        }
        "settingsThemeNotSavedNotice" => error_notice(params, api::settings_theme_not_saved_notice),
        "networkPeerNotSavedNotice" => error_notice(params, api::network_peer_not_saved_notice),
        "networkPeerNotRemovedNotice" => error_notice(params, api::network_peer_not_removed_notice),
        _ => Err(format!("unknown method: {method}")),
    }
}

fn location_track_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "locationTrackLoadFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::location_track_load_failed_notice(&p.peer_id, &p.error))
        }
        "locationTrackExportFailedNotice" => {
            error_notice(params, api::location_track_export_failed_notice)
        }
        _ => Err(format!("unknown method: {method}")),
    }
}

fn is_placeholder_notice(method: &str) -> bool {
    matches!(
        method,
        |"messageBodyEmptyNotice"| "noMessagesYetPlaceholder"
            | "serviceNotRunningPlaceholder"
            | "offlineLabel"
            | "noSharesYetPlaceholder"
            | "emptyGroupListPlaceholder"
            | "noContactsYetPlaceholder"
            | "noContactsMatchPlaceholder"
            | "noShareManifestPlaceholder"
            | "shareManifestEmptyPlaceholder"
            | "noShareGrantsPlaceholder"
            | "shareNetworkNoPeersPlaceholder"
            | "shareDiscoveryNoPeersPlaceholder"
            | "shareDiscoveryNoOffersPlaceholder"
            | "shareLocalRootNotBound"
            | "noDmMessagesPlaceholder"
            | "noGroupMessagesPlaceholder"
            | "logsCopiedNotice"
            | "logsNothingToCopyNotice"
            | "logsCopyFailedNotice"
            | "logsClearFailedNotice"
            | "messagesCopyFailedNotice"
    )
}

fn placeholder_notices(method: &str) -> Result<Value, String> {
    match method {
        "messageBodyEmptyNotice" => ok(crate::fmt::message_body_empty_notice().to_owned()),
        "noMessagesYetPlaceholder" => ok(crate::fmt::no_messages_yet_placeholder().to_owned()),
        "serviceNotRunningPlaceholder" => {
            ok(crate::fmt::service_not_running_placeholder().to_owned())
        }
        "offlineLabel" => ok(crate::fmt::offline_label().to_owned()),
        "noSharesYetPlaceholder" => ok(crate::fmt::no_shares_yet_placeholder().to_owned()),
        "emptyGroupListPlaceholder" => ok(crate::fmt::empty_group_list_placeholder().to_owned()),
        "noContactsYetPlaceholder" => ok(crate::fmt::no_contacts_yet_placeholder().to_owned()),
        "noContactsMatchPlaceholder" => ok(crate::fmt::no_contacts_match_placeholder().to_owned()),
        "noShareManifestPlaceholder" => ok(crate::fmt::no_share_manifest_placeholder().to_owned()),
        "shareManifestEmptyPlaceholder" => {
            ok(crate::fmt::share_manifest_empty_placeholder().to_owned())
        }
        "noShareGrantsPlaceholder" => ok(crate::fmt::no_share_grants_placeholder().to_owned()),
        "shareNetworkNoPeersPlaceholder" => {
            ok(crate::fmt::share_network_no_peers_placeholder().to_owned())
        }
        "shareDiscoveryNoPeersPlaceholder" => {
            ok(crate::fmt::share_discovery_no_peers_placeholder().to_owned())
        }
        "shareDiscoveryNoOffersPlaceholder" => {
            ok(crate::fmt::share_discovery_no_offers_placeholder().to_owned())
        }
        "shareLocalRootNotBound" => ok(crate::fmt::share_local_root_not_bound().to_owned()),
        "noDmMessagesPlaceholder" => ok(crate::fmt::no_dm_messages_placeholder().to_owned()),
        "noGroupMessagesPlaceholder" => ok(crate::fmt::no_group_messages_placeholder().to_owned()),
        "logsCopiedNotice" => ok(crate::fmt::logs_copied_notice().to_owned()),
        "logsNothingToCopyNotice" => ok(crate::fmt::logs_nothing_to_copy_notice().to_owned()),
        "logsCopyFailedNotice" => ok(crate::fmt::logs_copy_failed_notice().to_owned()),
        "logsClearFailedNotice" => ok(crate::fmt::logs_clear_failed_notice().to_owned()),
        "messagesCopyFailedNotice" => ok(crate::fmt::messages_copy_failed_notice().to_owned()),
        _ => Err(format!("unknown method: {method}")),
    }
}

pub(super) fn notices(method: &str, params: Value) -> Result<Value, String> {
    if is_placeholder_notice(method) {
        return placeholder_notices(method);
    }
    match method {
        "messagesCopiedNotice" => {
            #[derive(serde::Deserialize)]
            struct P {
                count: u32,
            }
            let p: P = parse(params)?;
            ok(api::messages_copied_notice(p.count))
        }
        "dmSendFailedNotice" => error_notice(params, crate::fmt::dm_send_failed_notice),
        "groupSendFailedNotice" => error_notice(params, crate::fmt::group_send_failed_notice),
        "groupAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::group_attachment_send_failed_notice)
        }
        "dmAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::dm_attachment_send_failed_notice)
        }
        "broadcastSendFailedNotice" => {
            error_notice(params, crate::fmt::broadcast_send_failed_notice)
        }
        "broadcastAttachmentSendFailedNotice" => {
            error_notice(params, crate::fmt::broadcast_attachment_send_failed_notice)
        }
        "callStartFailedNotice" => error_notice(params, crate::fmt::call_start_failed_notice),
        "deviceIntroSendFailedNotice" => {
            error_notice(params, crate::fmt::device_intro_send_failed_notice)
        }
        "deviceIntroSentNotice" => {
            #[derive(serde::Deserialize)]
            struct P {
                label: String,
            }
            let p: P = parse(params)?;
            ok(crate::fmt::device_intro_sent_notice(&p.label))
        }
        "messageEditFailedNotice" => error_notice(params, crate::fmt::message_edit_failed_notice),
        "messageDeleteFailedNotice" => {
            error_notice(params, crate::fmt::message_delete_failed_notice)
        }
        "messageDeleteSummaryNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                deleted: u32,
                failed: u32,
            }
            let p: P = parse(params)?;
            ok(api::message_delete_summary_notice(p.deleted, p.failed))
        }
        "deleteMessageConfirmTitle" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                count: u32,
            }
            let p: P = parse(params)?;
            ok(api::delete_message_confirm_title(p.count))
        }
        "deleteMessageConfirmBody" => ok(api::delete_message_confirm_body()),
        "deleteMessageConfirmButton" => ok(api::delete_message_confirm_button()),
        "groupCreateFailedNotice" => error_notice(params, crate::fmt::group_create_failed_notice),
        "groupJoinedNotice" => display_notice(params, crate::fmt::group_joined_notice),
        "groupInviteFailedNotice" => error_notice(params, crate::fmt::group_invite_failed_notice),
        "directInviteGenerateFailedNotice" => {
            error_notice(params, api::direct_invite_generate_failed_notice)
        }
        "directInviteCopiedNotice" => ok(api::direct_invite_copied_notice()),
        "directInviteNotAcceptedNotice" => {
            error_notice(params, api::direct_invite_not_accepted_notice)
        }
        "locationTrackLoadFailedNotice" | "locationTrackExportFailedNotice" => {
            location_track_notices(method, params)
        }
        "settingsNotificationNotSavedNotice"
        | "settingsDhtModeNotSavedNotice"
        | "settingsDhtAddressesNotSavedNotice"
        | "settingsThemeNotSavedNotice"
        | "networkPeerNotSavedNotice"
        | "networkPeerNotRemovedNotice"
        | "networkPeerSavedNotice" => settings_notices(method, params),
        "dialingPeerNotice"
        | "dialPeerFailedNotice"
        | "peerLookupStartedNotice"
        | "peerLookupFailedNotice"
        | "enterPeerIdToLookupNotice"
        | "locationSettingsLoadFailedNotice"
        | "locationShareFailedNotice"
        | "locationShareStopFailedNotice"
        | "friendRequestSentNotice"
        | "friendRequestSendFailedNotice" => peer_action_notices(method, params),
        "groupLeftNotice" => display_notice(params, crate::fmt::group_left_notice),
        "groupLeaveFailedNotice" => error_notice(params, crate::fmt::group_leave_failed_notice),
        other => share_notices(other, params),
    }
}

fn share_submission_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "shareSnapshotSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                revision: u64,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_snapshot_submitted_notice(p.revision, &p.peer_id))
        }
        "shareDeletionSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                count: u64,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_deletion_submitted_notice(p.count, &p.peer_id))
        }
        "shareManifestRequestedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_manifest_requested_notice(&p.peer_id))
        }
        "shareManifestRequestFailedNotice" => ok(error_notice(
            params,
            api::share_manifest_request_failed_notice,
        )?),
        "shareReadvertisedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_readvertised_notice(&p.peer_id))
        }
        "shareReadvertiseFailedNotice" => {
            ok(error_notice(params, api::share_readvertise_failed_notice)?)
        }
        "shareOfferBuildFailedNotice" => {
            ok(error_notice(params, api::share_offer_build_failed_notice)?)
        }
        "shareDiscoveryRequestedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_discovery_requested_notice(&p.peer_id))
        }
        "shareDiscoveryRequestFailedNotice" => ok(error_notice(
            params,
            api::share_discovery_request_failed_notice,
        )?),
        "shareDiscoveredAddedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                name: String,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_discovered_added_notice(&p.name, &p.peer_id))
        }
        "shareDiscoveredAddFailedNotice" => ok(error_notice(
            params,
            api::share_discovered_add_failed_notice,
        )?),
        _ => Err(format!("unknown method: {method}")),
    }
}

fn share_notices(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "shareSnapshotSubmittedNotice"
        | "shareDeletionSubmittedNotice"
        | "shareManifestRequestedNotice"
        | "shareManifestRequestFailedNotice"
        | "shareReadvertisedNotice"
        | "shareReadvertiseFailedNotice"
        | "shareOfferBuildFailedNotice"
        | "shareDiscoveryRequestedNotice"
        | "shareDiscoveryRequestFailedNotice"
        | "shareDiscoveredAddedNotice"
        | "shareDiscoveredAddFailedNotice" => share_submission_notices(method, params),
        "shareDeleteFailedNotice" => error_notice(params, api::share_delete_failed_notice),
        "shareDeletedNotice" => name_notice(params, api::share_deleted_notice),
        "shareCreateFailedNotice" => error_notice(params, api::share_create_failed_notice),
        "shareCreatedNotice" => name_notice(params, api::share_created_notice),
        "shareBindFolderFailedNotice" => error_notice(params, api::share_bind_folder_failed_notice),
        "shareClearFolderFailedNotice" => {
            error_notice(params, api::share_clear_folder_failed_notice)
        }
        "shareSnapshotFailedNotice" => error_notice(params, api::share_snapshot_failed_notice),
        "shareAddFilesFailedNotice" => error_notice(params, api::share_add_files_failed_notice),
        "shareBindFolderRequiredNotice" => ok(api::share_bind_folder_required_notice()),
        "shareUploadNoBytesNotice" => ok(api::share_upload_no_bytes_notice()),
        "sharePickFolderFailedNotice" => error_notice(params, api::share_pick_folder_failed_notice),
        "sharePickFilesFailedNotice" => error_notice(params, api::share_pick_files_failed_notice),
        "shareUploadFileFailedNotice" => error_notice(params, api::share_upload_file_failed_notice),
        "sharePublishFailedNotice" => error_notice(params, api::share_publish_failed_notice),
        "shareInitialRevisionNoPreviousNotice" => {
            ok(api::share_initial_revision_no_previous_notice())
        }
        "shareManifestRefreshRequiredNotice" => ok(api::share_manifest_refresh_required_notice()),
        "sharePublishPeerRequiredNotice" => ok(api::share_publish_peer_required_notice()),
        "shareRenamePeerRequiredNotice" => ok(api::share_rename_peer_required_notice()),
        "shareManifestStaleForPublishNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                share_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_manifest_stale_for_publish_notice(&p.share_id))
        }
        "shareManifestEmptyNotice" => ok(api::share_manifest_empty_notice()),
        "shareRevisionSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                revision: u64,
            }
            let p: P = parse(params)?;
            ok(api::share_revision_submitted_notice(p.revision))
        }
        "shareVisibilityNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                kind: String,
                public_write: bool,
            }
            let p: P = parse(params)?;
            ok(api::share_visibility_notice(&p.kind, p.public_write))
        }
        "shareRenameSubmittedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                old_path: String,
                new_path: String,
                peer_id: String,
            }
            let p: P = parse(params)?;
            ok(api::share_rename_submitted_notice(
                &p.old_path,
                &p.new_path,
                &p.peer_id,
            ))
        }
        "shareVisibilityChangeFailedNotice" => {
            error_notice(params, api::share_visibility_change_failed_notice)
        }
        "shareGrantSetFailedNotice" => error_notice(params, api::share_grant_set_failed_notice),
        "shareGrantRevokeFailedNotice" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct P {
                user_id: String,
                error: String,
            }
            let p: P = parse(params)?;
            ok(api::share_grant_revoke_failed_notice(&p.user_id, &p.error))
        }
        other => Err(format!("method not routed to notices: {other}")),
    }
}
