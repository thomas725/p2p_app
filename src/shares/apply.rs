//! Deferred share-manifest application: blobs may arrive after the manifest,
//! so a manifest is queued until every blob it references is local, then
//! applied. Policy stays in `crate::shares`; this is the apply orchestration.

use super::{ApplyStats, ShareManifest, apply_manifest};
use crate::p2plog_debug;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

/// A manifest waiting for the blobs it references to finish downloading.
pub(super) struct PendingApply {
    /// Peer that served the manifest (and is serving its blobs).
    peer_id: String,
    /// Manifest we were on before this one, for safe deletion tracking.
    previous: Option<ShareManifest>,
    /// Manifest to apply once every blob is present.
    manifest: ShareManifest,
    /// Content addresses still missing from the local store.
    missing: BTreeSet<String>,
}

pub(super) fn pending_applies() -> &'static Mutex<BTreeMap<String, PendingApply>> {
    static PENDING: OnceLock<Mutex<BTreeMap<String, PendingApply>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Summary of a deferred manifest application, surfaced as a swarm event so
/// frontends can refresh the share's local folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareApplyResult {
    /// Peer that supplied the last missing blob.
    pub peer_id: String,
    /// Share that was applied.
    pub share_id: String,
    /// Revision now installed in the local folder.
    pub revision: u64,
    /// Files written and removed by the apply.
    pub stats: ApplyStats,
}

/// Outcome of registering a received manifest for application.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct QueueApplyResult {
    /// Content addresses the caller must fetch before the manifest can apply.
    pub missing: Vec<String>,
    /// Manifests applied immediately because every blob was already local.
    pub applied: Vec<ShareApplyResult>,
}

/// Apply one fully-downloaded manifest to its bound folder, if the share still
/// exists, is still bound, and is at exactly the revision being applied.
///
/// A newer manifest may have been saved while we were downloading; never apply
/// an older snapshot over it.
pub(super) fn apply_ready(apply: PendingApply) -> Option<ShareApplyResult> {
    let (root, current_revision) = super::get_share(&apply.manifest.share_id)
        .ok()
        .flatten()
        .and_then(|share| share.local_root.map(|root| (root, share.revision)))?;
    if apply.manifest.revision != current_revision {
        return None;
    }
    match apply_manifest(
        &apply.manifest.share_id,
        Path::new(&root),
        apply.previous.as_ref(),
        &apply.manifest,
    ) {
        Ok(stats) => Some(ShareApplyResult {
            peer_id: apply.peer_id,
            share_id: apply.manifest.share_id,
            revision: apply.manifest.revision,
            stats,
        }),
        Err(error) => {
            p2plog_debug(format!(
                "failed to apply share {}: {error}",
                apply.manifest.share_id
            ));
            None
        }
    }
}

/// Register a received manifest for application once all of its blobs are
/// locally available.
///
/// The manifest should already be persisted (so GC sees its blob references);
/// `previous` is the manifest that was stored before it, captured by the caller
/// ahead of that write. A later manifest for the same share supersedes an
/// earlier pending one, so the folder always converges on the newest revision.
///
/// When every blob is already local (a rename/delete-only snapshot or a repeat
/// fetch) the manifest is applied immediately rather than waiting forever for
/// a blob-arrival notification that will never come.
#[must_use]
pub fn queue_apply(
    peer_id: String,
    previous: Option<ShareManifest>,
    manifest: ShareManifest,
) -> QueueApplyResult {
    let missing: BTreeSet<String> = manifest
        .entries
        .iter()
        .filter(|entry| crate::files::file_path(&entry.file_id).is_none())
        .map(|entry| entry.file_id.clone())
        .collect();
    let mut pending = pending_applies()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    // A later manifest supersedes any earlier pending one for this share.
    pending.remove(&manifest.share_id);
    if missing.is_empty() {
        drop(pending);
        let apply = PendingApply {
            peer_id,
            previous,
            manifest,
            missing,
        };
        return QueueApplyResult {
            missing: Vec::new(),
            applied: apply_ready(apply).into_iter().collect(),
        };
    }
    let ids = missing.iter().cloned().collect();
    pending.insert(
        manifest.share_id.clone(),
        PendingApply {
            peer_id,
            previous,
            manifest,
            missing,
        },
    );
    drop(pending);
    QueueApplyResult {
        missing: ids,
        applied: Vec::new(),
    }
}

/// Note that a blob arrived and apply every share that was waiting on it.
/// `peer_id` is the peer that delivered the blob, attributed to any apply it
/// completes.
///
/// A share whose local root is not bound yet is dropped from the pending set:
/// there is nowhere to apply it, and the manifest is already persisted for a
/// later explicit refresh.
#[must_use]
pub fn note_blob_available(file_id: &str, peer_id: &str) -> Vec<ShareApplyResult> {
    let completed: Vec<PendingApply> = {
        let mut pending = pending_applies()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut ready = Vec::new();
        for apply in pending.values_mut() {
            apply.missing.remove(file_id);
            if apply.missing.is_empty() {
                ready.push(apply.manifest.share_id.clone());
            }
        }
        let completed: Vec<PendingApply> = ready
            .into_iter()
            .filter_map(|share_id| pending.remove(&share_id))
            .collect();
        drop(pending);
        completed
    };

    completed
        .into_iter()
        .map(|apply| PendingApply {
            peer_id: peer_id.to_string(),
            ..apply
        })
        .filter_map(apply_ready)
        .collect()
}

/// Drop pending applications whose serving peer disconnected. Their blobs can
/// no longer arrive, so leaving them queued would wedge future revisions.
///
/// This is deliberately coarse: it drops every pending apply from that peer,
/// not just ones tied to a specific blob. Pending applies are per-share and
/// short-lived, so a reconnect re-queues them on the next manifest.
pub fn abandon_pending_from(peer_id: &str) {
    let mut pending = pending_applies()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    pending.retain(|_, apply| apply.peer_id != peer_id);
}

/// Drop a single share's pending apply (used when the share is deleted).
pub(super) fn abandon_pending_for_share(share_id: &str) {
    let mut pending = pending_applies()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    pending.remove(share_id);
}
