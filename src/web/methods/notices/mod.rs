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

fn search_active_notice(params: Value, f: fn(bool) -> String) -> Result<Value, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct P {
        search_active: bool,
    }
    let p: P = parse(params)?;
    ok(f(p.search_active))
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
                | "firstRunSetupNotice"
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
                | "groupLeaveConfirmTitle"
                | "groupLeaveConfirmBody"
                | "groupLeaveConfirmButton"
                | "groupLeaveMenuLabel"
                | "messagesCopiedNotice"
                | "dmSendFailedNotice"
                | "groupSendFailedNotice"
                | "groupAttachmentSendFailedNotice"
                | "dmAttachmentSendFailedNotice"
                | "broadcastSendFailedNotice"
                | "broadcastAttachmentSendFailedNotice"
                | "callStartFailedNotice"
                | "deviceIntroSendFailedNotice"
                | "deviceIntroSentNotice"
                | "messageEditFailedNotice"
                | "messageDeleteFailedNotice"
                | "messageDeleteSummaryNotice"
                | "deleteMessageConfirmTitle"
                | "deleteMessageConfirmBody"
                | "deleteMessageConfirmButton"
                | "deleteMessageCancelButton"
                | "contactsEmptyPlaceholder"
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
mod actions;
use actions::{location_track_notices, peer_action_notices, settings_notices};

mod placeholders;
use placeholders::{is_placeholder_notice, placeholder_notices};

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
        "contactsEmptyPlaceholder" => search_active_notice(params, api::contacts_empty_placeholder),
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
        | "networkPeerSavedNotice"
        | "firstRunSetupNotice" => settings_notices(method, params),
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
        "groupLeaveConfirmTitle" => display_notice(params, api::group_leave_confirm_title),
        "groupLeaveConfirmBody" => ok(api::group_leave_confirm_body().to_owned()),
        "groupLeaveConfirmButton" => ok(api::group_leave_confirm_button().to_owned()),
        "groupLeaveMenuLabel" => ok(api::group_leave_menu_label().to_owned()),
        other => shares::share_notices(other, params),
    }
}
