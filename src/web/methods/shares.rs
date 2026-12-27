//! Share method dispatch, split out of [`super`].

use super::{json, ok, parse};
use crate::api;
use serde_json::Value;

use super::super::params::{
    AcceptShareOfferParams, AddFilesToShareParams, AddUploadedFileToShareParams,
    IsShareOwnerParams, MergeDiscoveredShareRowsParams, PeerIdParams, PublishShareSnapshotParams,
    RequestShareManifestParams, SaveShareManifestParams, ShareGrantParams, ShareIdParams,
    ShareKindLabelParams, ShareListMetaParams, ShareLocalRootLabelParams, ShareModeLabelParams,
    SharePublicWriteLabelParams, ShareVisibilityParams, SnapshotShareParams, WebCreateShareParams,
    WebRenameShareManifestEntryParams, WebReviseShareManifestForDeletionParams,
};

fn add_uploaded_file_to_share_arm(params: Value) -> Result<Value, String> {
    let p: AddUploadedFileToShareParams = parse(params)?;
    json(api::add_uploaded_file_to_share(
        &p.share_id,
        &p.file_id,
        &p.path,
        p.mime,
    ))
}

fn merge_discovered_share_rows(params: Value) -> Result<Value, String> {
    let p: MergeDiscoveredShareRowsParams = parse(params)?;
    let rows = p
        .rows
        .into_iter()
        .map(|row| api::MobileDiscoveredShare {
            peer_id: row.peer_id,
            offer: crate::shares::ShareOffer::from(row.offer),
        })
        .collect();
    let merged =
        api::merge_discovered_share_rows(rows, p.peer_id, crate::shares::ShareOffer::from(p.offer));
    let out: Vec<crate::shares_json::DiscoveredShareJson> = merged
        .into_iter()
        .map(|row| {
            crate::shares_json::DiscoveredShareJson::from(&crate::shares::DiscoveredShare::from(
                row,
            ))
        })
        .collect();
    json(Ok(out))
}

fn share_label_methods(method: &str, params: Value) -> Result<Value, String> {
    match method {
        "isShareOwner" => {
            let p: IsShareOwnerParams = parse(params)?;
            ok(api::is_share_owner(&p.owner_user_id, p.own_user_id))
        }
        "sharePublicWriteLabel" => {
            let p: SharePublicWriteLabelParams = parse(params)?;
            ok(api::share_public_write_label(p.public_write))
        }
        "shareKindLabel" => {
            let p: ShareKindLabelParams = parse(params)?;
            ok(api::share_kind_label(p.kind))
        }
        "shareModeLabel" => {
            let p: ShareModeLabelParams = parse(params)?;
            ok(api::share_mode_label(p.mode))
        }
        "shareLocalRootLabel" => {
            let p: ShareLocalRootLabelParams = parse(params)?;
            ok(api::share_local_root_label(p.local_root))
        }
        "shareListMeta" => {
            let p: ShareListMetaParams = parse(params)?;
            ok(api::share_list_meta(p.kind, p.revision, p.has_local_root))
        }
        other => Err(format!("method not routed to share labels: {other}")),
    }
}

pub(super) fn shares(method: &str, params: Value) -> Result<Value, String> {
    if matches!(
        method,
        "isShareOwner"
            | "sharePublicWriteLabel"
            | "shareKindLabel"
            | "shareModeLabel"
            | "shareLocalRootLabel"
            | "shareListMeta"
    ) {
        return share_label_methods(method, params);
    }
    match method {
        "createShare" => {
            let p: WebCreateShareParams = parse(params)?;
            reject_web_share_root(p.local_root.as_deref())?;
            json(api::create_share(api::CreateShareParams {
                name: p.name,
                kind: p.kind,
                public_write: p.public_write,
                local_root: None,
            }))
        }
        "listShares" => json(api::list_shares()),
        m @ ("getShare" | "deleteShare" | "listShareGrants" | "loadShareManifest") => {
            share_id_methods(m, params)
        }
        "bindShare" => {
            // A browser has no server-local folder to bind: a non-null root is
            // a path escape attempt and a null root is a meaningless no-op that
            // would silently clear a native binding. Validate the share id
            // first (so malformed params still report `invalid params:`) then
            // reject the operation outright.
            let _: ShareIdParams = parse(params)?;
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "setShareVisibility" => {
            let p: ShareVisibilityParams = parse(params)?;
            json(api::set_share_visibility(
                &p.share_id,
                &p.kind,
                p.public_write,
            ))
        }
        "setShareGrant" => {
            let p: ShareGrantParams = parse(params)?;
            let mode = p
                .mode
                .ok_or_else(|| "invalid params: missing mode".to_string())?;
            json(api::set_share_grant(&p.share_id, &p.user_id, &mode))
        }
        "removeShareGrant" => {
            let p: ShareGrantParams = parse(params)?;
            json(api::remove_share_grant(&p.share_id, &p.user_id))
        }
        m @ ("reviseShareManifestForDeletion" | "reviseShareManifestForRename") => {
            revise_share_manifest(m, params)
        }
        "saveShareManifest" => {
            // The raw store write bypasses ACLs and base_revision checks. Web
            // clients must use publishShareSnapshot, which goes through the
            // owner's swarm handler and rejects stale submissions. Parse first
            // so a malformed payload still reports `invalid params:`.
            let SaveShareManifestParams { share_id, manifest } = parse(params)?;
            let _ = (share_id, crate::shares::ShareManifest::from(manifest));
            Err("direct share manifest writes are not supported over the web transport; use publishShareSnapshot".into())
        }
        "acceptShareOffer" => {
            let p: AcceptShareOfferParams = parse(params)?;
            json(api::accept_share_offer(crate::shares::ShareOffer::from(
                p.offer,
            )))
        }
        "mergeDiscoveredShareRows" => merge_discovered_share_rows(params),
        "snapshotShare" => {
            let _root = parse::<SnapshotShareParams>(params)?.root;
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "addFilesToShare" => {
            let AddFilesToShareParams {
                share_id,
                paths,
                allow_symlinks,
            } = parse(params)?;
            let _ = (share_id, paths, allow_symlinks);
            Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into())
        }
        "addUploadedFileToShare" => add_uploaded_file_to_share_arm(params),
        "requestPeerShares" => {
            let p: PeerIdParams = parse(params)?;
            json(api::request_peer_shares(&p.peer_id))
        }
        "requestShareManifest" => {
            let p: RequestShareManifestParams = parse(params)?;
            json(api::request_share_manifest(&p.peer_id, &p.share_id))
        }
        "readvertiseShare" => {
            let p: RequestShareManifestParams = parse(params)?;
            json(api::readvertise_share(&p.share_id, &p.peer_id))
        }
        "publishShareSnapshot" => {
            let p: PublishShareSnapshotParams = parse(params)?;
            json(api::publish_share_snapshot(
                &p.peer_id,
                p.base_revision,
                crate::shares::ShareManifest::from(p.manifest),
            ))
        }
        other => Err(format!("method not routed to shares: {other}")),
    }
}

/// Share methods whose only input is a share id.
fn share_id_methods(method: &str, params: Value) -> Result<Value, String> {
    let p: ShareIdParams = parse(params)?;
    match method {
        "getShare" => json(api::get_share(&p.share_id)),
        "deleteShare" => json(api::delete_share(&p.share_id)),
        "listShareGrants" => json(api::list_share_grants(&p.share_id)),
        "loadShareManifest" => {
            let manifest = api::load_share_manifest(&p.share_id)?
                .as_ref()
                .map(crate::shares_json::ShareManifestJson::from);
            ok(manifest)
        }
        other => Err(format!("method not routed to share-id methods: {other}")),
    }
}

const WEB_LOCAL_SHARE_ROOT_UNSUPPORTED: &str =
    "server-local share roots are not supported over the web transport";

fn reject_web_share_root(root: Option<&str>) -> Result<(), String> {
    if root.is_some() {
        return Err(WEB_LOCAL_SHARE_ROOT_UNSUPPORTED.into());
    }
    Ok(())
}

/// Build (but never persist) a revised manifest snapshot. Deletion and rename
/// share the same JSON response shape; Rust still owns the stored snapshot.
fn revise_share_manifest(method: &str, params: Value) -> Result<Value, String> {
    let manifest = if method == "reviseShareManifestForDeletion" {
        let p: WebReviseShareManifestForDeletionParams = parse(params)?;
        api::revise_share_manifest_for_deletion(api::ReviseShareManifestForDeletionParams {
            share_id: p.share_id,
            removed_paths: p.removed_paths,
        })?
    } else {
        let p: WebRenameShareManifestEntryParams = parse(params)?;
        api::revise_share_manifest_for_rename(api::RenameShareManifestEntryParams {
            share_id: p.share_id,
            old_path: p.old_path,
            new_path: p.new_path,
        })?
    };
    json(Ok(crate::shares_json::ShareManifestJson::from(&manifest)))
}
