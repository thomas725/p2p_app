//! Notice/placeholder string dispatch, split out of [`super`].

pub(super) use super::super::params::parse;
pub(super) use super::ok;
use crate::api;

mod shares;
use serde_json::Value;

pub(super) fn error_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        error: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.error))
}

pub(super) fn name_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.name))
}

pub(super) fn display_notice(params: Value, f: fn(&str) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        display_name: String,
    }
    let p: P = parse(params)?;
    ok(f(&p.display_name))
}

fn count_notice(params: Value, f: fn(u32) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        count: u32,
    }
    let p: P = parse(params)?;
    ok(f(p.count))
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
                | "friendRequestsSectionLabel"
                | "friendsSectionLabel"
                | "discoveredPeersSectionLabel"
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
                | "deleteMessageCancelButton"
                | "shareDeleteFailedNotice"
                | "shareDeletedNotice"
                | "shareDeleteConfirmTitle"
                | "shareDeleteConfirmBody"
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
        "friendRequestsSectionLabel" => count_notice(params, api::friend_requests_section_label),
        "friendsSectionLabel" => count_notice(params, api::friends_section_label),
        "discoveredPeersSectionLabel" => count_notice(params, api::discovered_peers_section_label),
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
            | "noFriendsYetPlaceholder"
            | "noPendingFriendRequestsPlaceholder"
            | "noDiscoveredPeersPlaceholder"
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
        "noFriendsYetPlaceholder" => ok(crate::fmt::no_friends_yet_placeholder().to_owned()),
        "noPendingFriendRequestsPlaceholder" => {
            ok(crate::fmt::no_pending_friend_requests_placeholder().to_owned())
        }
        "noDiscoveredPeersPlaceholder" => {
            ok(crate::fmt::no_discovered_peers_placeholder().to_owned())
        }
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
        "messagesCopiedNotice" => count_notice(params, api::messages_copied_notice),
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
        "deleteMessageCancelButton" => ok(api::delete_message_cancel_button()),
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
        | "friendRequestsSectionLabel"
        | "friendsSectionLabel"
        | "discoveredPeersSectionLabel"
        | "locationSettingsLoadFailedNotice"
        | "locationShareFailedNotice"
        | "locationShareStopFailedNotice"
        | "friendRequestSentNotice"
        | "friendRequestSendFailedNotice" => peer_action_notices(method, params),
        "groupLeftNotice" => display_notice(params, crate::fmt::group_left_notice),
        "groupLeaveFailedNotice" => error_notice(params, crate::fmt::group_leave_failed_notice),
        other => shares::share_notices(other, params),
    }
}
