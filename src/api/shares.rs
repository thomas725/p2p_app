//! File-share/folder-sync FRB/web facade, split out of [`super`].
//!
//! DTOs and store/network actions for the share lane; policy (ACLs,
//! revisions, snapshots) stays in [`crate::shares`]. Re-exported through
//! `crate::api` so FRB/web call paths are unchanged.

use super::get_my_user_id;
// --- File shares / folder sync ---

/// One share as both frontends see it. The domain type is deliberately not
/// serializable, so this DTO keeps the FRB and web JSON shapes identical.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileShare {
    /// Stable id shared with peers on the wire.
    pub share_id: String,
    /// Verified id of the owning account.
    pub owner_user_id: String,
    /// Human-readable share name.
    pub name: String,
    /// `private` or `public`.
    pub kind: String,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Real local directory bound to this share, if any.
    pub local_root: Option<String>,
    /// Current manifest revision.
    pub revision: i64,
}

impl From<crate::shares::Share> for MobileShare {
    fn from(share: crate::shares::Share) -> Self {
        Self {
            share_id: share.share_id,
            owner_user_id: share.owner_user_id,
            name: share.name,
            kind: crate::shares::kind_label(share.kind).to_string(),
            public_write: share.public_write,
            local_root: share.local_root,
            revision: i64::try_from(share.revision).unwrap_or(i64::MAX),
        }
    }
}

/// One target user's permission on a share.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileShareGrant {
    /// Verified target user id.
    pub user_id: String,
    /// `readonly` or `readwrite`.
    pub mode: String,
}

impl From<crate::shares::ShareGrant> for MobileShareGrant {
    fn from(grant: crate::shares::ShareGrant) -> Self {
        Self {
            user_id: grant.user_id,
            mode: crate::shares::mode_label(grant.mode).to_string(),
        }
    }
}

pub(super) fn parse_share_kind(kind: &str) -> Result<crate::shares::ShareKind, String> {
    match kind {
        "private" => Ok(crate::shares::ShareKind::Private),
        "public" => Ok(crate::shares::ShareKind::Public),
        other => Err(format!("invalid share kind: {other}")),
    }
}

pub(super) fn parse_share_mode(mode: &str) -> Result<crate::shares::ShareMode, String> {
    match mode {
        "readonly" => Ok(crate::shares::ShareMode::ReadOnly),
        "readwrite" => Ok(crate::shares::ShareMode::ReadWrite),
        other => Err(format!("invalid share mode: {other}")),
    }
}

fn local_share_owner() -> Result<String, String> {
    get_my_user_id()?.ok_or_else(|| "local user is not provisioned".to_string())
}

/// Input for [`create_share`]. Grouping the optional native path keeps the FRB
/// signature stable while letting the wrapper consume every owned argument.
#[derive(Debug, Clone)]
pub struct CreateShareParams {
    /// Human-readable share name.
    pub name: String,
    /// `private` or `public`.
    pub kind: String,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Real local directory bound to this share, if any.
    pub local_root: Option<String>,
}

/// Whether the local identity owns a share.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn is_share_owner(owner_user_id: &str, own_user_id: Option<String>) -> bool {
    crate::shares::is_share_owner(owner_user_id, own_user_id.as_deref())
}

/// Canonical label for a share's public-write flag.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_public_write_label(public_write: bool) -> String {
    crate::fmt::share_public_write_label(public_write).to_string()
}

/// Canonical label for a share kind string (`public` else `private`).
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_kind_label(kind: String) -> String {
    let kind = if kind.trim().eq_ignore_ascii_case("public") {
        crate::shares::ShareKind::Public
    } else {
        crate::shares::ShareKind::Private
    };
    crate::shares::kind_label(kind).to_string()
}

/// Canonical label for a grant mode string (`readwrite` else `readonly`).
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_mode_label(mode: String) -> String {
    let mode = if mode.trim().eq_ignore_ascii_case("readwrite") {
        crate::shares::ShareMode::ReadWrite
    } else {
        crate::shares::ShareMode::ReadOnly
    };
    crate::shares::mode_label(mode).to_string()
}

/// Canonical label for a share's local root.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_local_root_label(local_root: Option<String>) -> String {
    crate::fmt::share_local_root_label(local_root.as_deref())
}

/// Canonical share-list meta line from a kind string, revision, and bound flag.
#[must_use]
#[flutter_rust_bridge::frb(sync)]
pub fn share_list_meta(kind: String, revision: u64, has_local_root: bool) -> String {
    crate::fmt::share_list_meta(&share_kind_label(kind), revision, has_local_root)
}

/// Create a share owned by this install's verified user.
///
/// # Errors
/// Returns an error for an invalid name/kind, a missing local user, or a DB failure.
pub fn create_share(params: CreateShareParams) -> Result<MobileShare, String> {
    let CreateShareParams {
        name,
        kind,
        public_write,
        local_root,
    } = params;
    let owner = local_share_owner()?;
    let share = crate::shares::create_share(
        &name,
        &owner,
        parse_share_kind(&kind)?,
        public_write,
        local_root.as_deref(),
    )
    .map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// List every locally known share, owned or accepted from a peer.
///
/// # Errors
/// Returns an error if the share table cannot be read.
pub fn list_shares() -> Result<Vec<MobileShare>, String> {
    let shares = crate::shares::list_shares().map_err(|error| error.to_string())?;
    Ok(shares.into_iter().map(Into::into).collect())
}

/// Load one share by id.
///
/// # Errors
/// Returns an error if the share table cannot be read.
pub fn get_share(share_id: &str) -> Result<Option<MobileShare>, String> {
    let share = crate::shares::get_share(share_id).map_err(|error| error.to_string())?;
    Ok(share.map(Into::into))
}

/// Input for [`bind_share`]. Grouping the optional native path keeps the FRB
/// signature stable while letting the wrapper consume every owned argument.
#[derive(Debug, Clone)]
pub struct BindShareParams {
    /// Share to bind.
    pub share_id: String,
    /// Real local directory, or `None` to clear the binding.
    pub local_root: Option<String>,
}

/// Bind (or clear) the real local folder backing a share.
///
/// # Errors
/// Returns an error for a missing share or a DB failure.
pub fn bind_share(params: BindShareParams) -> Result<(), String> {
    let BindShareParams {
        share_id,
        local_root,
    } = params;
    crate::shares::set_local_root(&share_id, local_root.as_deref())
        .map_err(|error| error.to_string())
}

/// Change a locally owned share's visibility and public-write flag.
///
/// The local user id is resolved here (never accepted from a client), and the
/// canonical store refuses peer-owned shares. `kind` is `private` or `public`.
///
/// # Errors
/// Returns an error for an invalid kind, a missing local user, a peer-owned or
/// unknown share, or a DB failure.
pub fn set_share_visibility(
    share_id: &str,
    kind: &str,
    public_write: bool,
) -> Result<MobileShare, String> {
    let owner = local_share_owner()?;
    let share =
        crate::shares::set_visibility(share_id, &owner, parse_share_kind(kind)?, public_write)
            .map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// Delete a share row. Blobs and the bound folder are left untouched.
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn delete_share(share_id: &str) -> Result<(), String> {
    crate::shares::delete_share(share_id).map_err(|error| error.to_string())
}

/// List the per-user grants on a share.
///
/// # Errors
/// Returns an error if the grant table cannot be read.
pub fn list_share_grants(share_id: &str) -> Result<Vec<MobileShareGrant>, String> {
    let grants = crate::shares::list_grants(share_id).map_err(|error| error.to_string())?;
    Ok(grants.into_iter().map(Into::into).collect())
}

/// Grant (or upgrade) one verified user's access to a private share.
///
/// # Errors
/// Returns an error for an invalid mode or a DB failure.
pub fn set_share_grant(share_id: &str, user_id: &str, mode: &str) -> Result<(), String> {
    crate::shares::set_grant(share_id, user_id, parse_share_mode(mode)?)
        .map_err(|error| error.to_string())
}

/// Revoke one user's grant immediately.
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn remove_share_grant(share_id: &str, user_id: &str) -> Result<(), String> {
    crate::shares::remove_grant(share_id, user_id).map_err(|error| error.to_string())
}

/// Load a share's current versioned manifest.
///
/// # Errors
/// Returns an error if the share has no manifest or the DB read fails.
pub fn load_share_manifest(share_id: &str) -> Result<Option<crate::shares::ShareManifest>, String> {
    match crate::shares::get_share(share_id).map_err(|error| error.to_string())? {
        Some(share) => Ok(share.manifest),
        None => Ok(None),
    }
}

/// Inputs for building a deletion revision of a share manifest.
#[derive(Debug, Clone)]
pub struct ReviseShareManifestForDeletionParams {
    /// Share whose canonical stored manifest is revised.
    pub share_id: String,
    /// Paths to remove; Rust validates them against the stored snapshot.
    pub removed_paths: Vec<String>,
}

/// Build the next revision of a share manifest after deleting selected paths.
///
/// The share id and paths are the only client input; Rust reads the canonical
/// snapshot and preserves its name, id and remaining entries before bumping the
/// revision. The returned manifest still goes through the owner's ACL and base
/// revision check when published.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an empty or unsafe
/// selection, paths absent from the manifest, or a DB failure.
pub fn revise_share_manifest_for_deletion(
    params: ReviseShareManifestForDeletionParams,
) -> Result<crate::shares::ShareManifest, String> {
    let ReviseShareManifestForDeletionParams {
        share_id,
        removed_paths,
    } = params;
    crate::shares::manifest_with_deletions(&share_id, &removed_paths)
        .map_err(|error| error.to_string())
}

/// Inputs for renaming one entry in a share manifest.
#[derive(Debug, Clone)]
pub struct RenameShareManifestEntryParams {
    /// Share whose canonical stored manifest is revised.
    pub share_id: String,
    /// Existing manifest path to rename.
    pub old_path: String,
    /// New manifest path; Rust validates it and rejects collisions.
    pub new_path: String,
}

/// Build the next revision of a share manifest after renaming one entry.
///
/// The share id and the two paths are the only client input; Rust reads the
/// canonical snapshot, validates both paths, rejects a missing source or a
/// colliding target and bumps the revision. The returned manifest still goes
/// through the owner's ACL and base revision check when published.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an invalid or
/// unchanged path, a missing source entry, a target that already exists, or a
/// DB failure.
pub fn revise_share_manifest_for_rename(
    params: RenameShareManifestEntryParams,
) -> Result<crate::shares::ShareManifest, String> {
    let RenameShareManifestEntryParams {
        share_id,
        old_path,
        new_path,
    } = params;
    crate::shares::manifest_with_renamed_entry(&share_id, &old_path, &new_path)
        .map_err(|error| error.to_string())
}

/// Persist a validated manifest and bump the share's revision.
///
/// # Errors
/// Returns an error for an invalid/mismatched manifest or a DB failure.
pub fn save_share_manifest(
    share_id: &str,
    manifest: crate::shares::ShareManifest,
) -> Result<(), String> {
    let manifest = Box::new(manifest);
    crate::shares::save_manifest(share_id, &manifest).map_err(|error| error.to_string())
}

/// Materialise a received offer as a local share row.
///
/// # Errors
/// Returns an error for an invalid offer or a DB failure.
pub fn accept_share_offer(offer: crate::shares::ShareOffer) -> Result<MobileShare, String> {
    let offer = Box::new(offer);
    let share = crate::shares::accept_offer(&offer, None).map_err(|error| error.to_string())?;
    Ok(share.into())
}

/// Snapshot a real local folder into content-addressed blobs and save the
/// resulting manifest. Only native installs can call this with a server path.
///
/// # Errors
/// Returns an error if the folder cannot be read, a blob cannot be stored, or
/// the share is unknown.
pub fn snapshot_share(share_id: &str, root: &str) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::snapshot_share(share_id, std::path::Path::new(root))
        .map_err(|error| error.to_string())
}

/// Add explicit local files to a share manifest.
///
/// Only native installs can call this with server-local paths; the web
/// transport rejects it because browsers cannot name server paths.
/// `allow_symlinks` is an explicit, user-confirmed override for symlinked files
/// or directory components; symlinks are rejected by default.
///
/// # Errors
/// Returns an error if the share is unknown, the manifest is stale/missing,
/// a source path is invalid, or the blob store/DB write fails.
pub fn add_files_to_share(
    share_id: &str,
    paths: &[String],
    allow_symlinks: bool,
) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::add_files_to_share(share_id, paths, allow_symlinks)
        .map_err(|error| error.to_string())
}

/// Add an already-uploaded (content-addressed) file to a share's manifest.
/// Web clients use this after `POST /api/upload` returns a `file_id`.
///
/// # Errors
/// Returns an error if the share or blob is unknown, or persistence fails.
pub fn add_uploaded_file_to_share(
    share_id: &str,
    file_id: &str,
    path: &str,
    mime: Option<String>,
) -> Result<crate::shares::ShareManifest, String> {
    crate::shares::add_uploaded_file_to_share(share_id, file_id, path, mime)
        .map_err(|error| error.to_string())
}

/// Ask a peer for every share we are allowed to read.
///
/// # Errors
/// Returns an error if the node is not running.
pub fn request_peer_shares(peer_id: &str) -> Result<(), String> {
    crate::mobile_node::queue_share_command(crate::SwarmCommand::ListShares {
        peer_id: peer_id.to_string(),
    })
}

/// Ask a share owner for its current manifest.
///
/// # Errors
/// Returns an error if the node is not running.
pub fn request_share_manifest(peer_id: &str, share_id: &str) -> Result<(), String> {
    crate::mobile_node::queue_share_command(crate::SwarmCommand::RequestShareManifest {
        peer_id: peer_id.to_string(),
        share_id: share_id.to_string(),
    })
}

/// Re-advertise one locally known share to a connected peer.
///
/// The offer is rebuilt by [`crate::shares::offer_for_share`], so a local-only
/// unknown-owner marker never becomes an ownership claim on the wire. Callers
/// pass only ids: no frontend can supply a hand-built offer here.
///
/// # Errors
/// Returns an error for an unknown share, a DB failure, or a node that is not
/// running.
pub fn readvertise_share(share_id: &str, peer_id: &str) -> Result<(), String> {
    let offer = crate::shares::offer_for_share(share_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("unknown share: {share_id}"))?;
    crate::mobile_node::queue_share_command(crate::SwarmCommand::SendShareOffer {
        peer_ids: vec![peer_id.to_string()],
        offer: Box::new(offer),
    })
}

/// One discovered share row (a peer's advertisement). Pairs a connection peer
/// with the offer it announced; the same share id from different peers is two
/// rows.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MobileDiscoveredShare {
    pub peer_id: String,
    pub offer: crate::shares::ShareOffer,
}

impl From<MobileDiscoveredShare> for crate::shares::DiscoveredShare {
    fn from(v: MobileDiscoveredShare) -> Self {
        Self {
            peer_id: v.peer_id,
            offer: v.offer,
        }
    }
}

impl From<crate::shares::DiscoveredShare> for MobileDiscoveredShare {
    fn from(v: crate::shares::DiscoveredShare) -> Self {
        Self {
            peer_id: v.peer_id,
            offer: v.offer,
        }
    }
}

/// Merge one discovered share offer into rows using Rust's canonical policy.
///
/// Empty `share_id` offers are ignored. An existing `(peer_id, share_id)` row
/// is replaced by the newer offer.
#[must_use]
pub fn merge_discovered_share_rows(
    rows: Vec<MobileDiscoveredShare>,
    peer_id: String,
    offer: crate::shares::ShareOffer,
) -> Vec<MobileDiscoveredShare> {
    let mut inner: Vec<crate::shares::DiscoveredShare> = rows.into_iter().map(Into::into).collect();
    crate::shares::merge_discovered_share(&mut inner, peer_id, offer);
    inner.into_iter().map(Into::into).collect()
}

/// Submit a new snapshot based on a specific revision. The owner rejects stale
/// writes so the caller must refresh and retry.
///
/// # Errors
/// Returns an error for a negative base revision or a node that is not running.
pub fn publish_share_snapshot(
    peer_id: &str,
    base_revision: i64,
    manifest: crate::shares::ShareManifest,
) -> Result<(), String> {
    let base_revision = u64::try_from(base_revision)
        .map_err(|_| "base revision must be non-negative".to_string())?;
    crate::mobile_node::queue_share_command(crate::SwarmCommand::PublishShareSnapshot {
        peer_id: peer_id.to_string(),
        base_revision,
        manifest: Box::new(manifest),
    })
}
