use serde_json::Value;

use crate::api;

use super::{error_notice, name_notice, ok, parse};

pub(super) fn share_submission_notices(method: &str, params: Value) -> Result<Value, String> {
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

pub(super) fn share_notices(method: &str, params: Value) -> Result<Value, String> {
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
        "shareDeleteConfirmTitle" => name_notice(params, api::share_delete_confirm_title),
        "shareDeleteConfirmBody" => ok(api::share_delete_confirm_body().to_owned()),
        "shareCreateFailedNotice" => error_notice(params, api::share_create_failed_notice),
        "shareCreatedNotice" => name_notice(params, api::share_created_notice),
        "shareBindFolderFailedNotice" => error_notice(params, api::share_bind_folder_failed_notice),
        "shareClearFolderFailedNotice" => {
            error_notice(params, api::share_clear_folder_failed_notice)
        }
        "shareSnapshotFailedNotice" => error_notice(params, api::share_snapshot_failed_notice),
        "shareAddFilesFailedNotice" => error_notice(params, api::share_add_files_failed_notice),
        "shareBindFolderRequiredNotice" => ok(api::share_bind_folder_required_notice()),
        "sharePublishSelectFilesHint" => ok(api::share_publish_select_files_hint()),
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
