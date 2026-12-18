//! Manifest revision builders (deletion and rename).

use super::{ShareManifest, get_share, validate_manifest, validate_share_path};
use color_eyre::eyre::eyre;
use std::collections::BTreeSet;

/// Build the next manifest revision by removing selected paths from the share's
/// canonical stored snapshot.
///
/// The caller supplies only a share id and paths: the id, name, remaining
/// entries and base revision all come from the DB, so a frontend cannot smuggle
/// a hand-built snapshot past the owner's ACL check. Empty selections, unsafe
/// paths, and paths that are not in the current manifest are rejected rather
/// than turning a mistaken click into a no-op revision.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an empty or
/// invalid selection, no matching entries, or a revised manifest that fails
/// validation.
pub fn manifest_with_deletions(
    share_id: &str,
    removed_paths: &[String],
) -> color_eyre::Result<ShareManifest> {
    if removed_paths.is_empty() {
        return Err(eyre!("no paths selected for deletion"));
    }
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    let mut manifest = share
        .manifest
        .ok_or_else(|| eyre!("share {share_id} has no published manifest"))?;
    if manifest.revision != share.revision {
        return Err(eyre!(
            "cached manifest revision {} does not match share revision {}",
            manifest.revision,
            share.revision
        ));
    }
    let mut removed = BTreeSet::new();
    for path in removed_paths {
        let normalized = validate_share_path(path).map_err(|error| eyre!("{error}"))?;
        removed.insert(normalized);
    }
    let before = manifest.entries.len();
    manifest
        .entries
        .retain(|entry| !removed.contains(&entry.path));
    if manifest.entries.len() == before {
        return Err(eyre!("no selected paths exist in the share manifest"));
    }
    manifest.revision = manifest.revision.saturating_add(1);
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Build the next manifest revision by renaming one entry in the share's
/// canonical stored snapshot.
///
/// The caller supplies only a share id and the old/new paths: the id, name,
/// remaining entries and base revision all come from the DB, so a frontend
/// cannot smuggle a hand-built snapshot past the owner's ACL check. Both paths
/// are validated, the source must exist and the target must not collide with
/// another entry; the entries stay sorted by path and the revision is bumped.
///
/// # Errors
/// Returns an error for an unknown share without a manifest, an invalid path,
/// an unchanged or missing source path, a target path already in the manifest,
/// or a revised manifest that fails validation.
pub fn manifest_with_renamed_entry(
    share_id: &str,
    old_path: &str,
    new_path: &str,
) -> color_eyre::Result<ShareManifest> {
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    let mut manifest = share
        .manifest
        .ok_or_else(|| eyre!("share {share_id} has no published manifest"))?;
    if manifest.revision != share.revision {
        return Err(eyre!(
            "cached manifest revision {} does not match share revision {}",
            manifest.revision,
            share.revision
        ));
    }
    let old_path = validate_share_path(old_path).map_err(|error| eyre!("{error}"))?;
    let new_path = validate_share_path(new_path).map_err(|error| eyre!("{error}"))?;
    if old_path == new_path {
        return Err(eyre!("old and new share path are identical"));
    }
    if !manifest.entries.iter().any(|entry| entry.path == old_path) {
        return Err(eyre!("share manifest has no entry {old_path:?}"));
    }
    if manifest.entries.iter().any(|entry| entry.path == new_path) {
        return Err(eyre!("share manifest already has an entry {new_path:?}"));
    }
    manifest
        .entries
        .iter_mut()
        .find(|entry| entry.path == old_path)
        .ok_or_else(|| eyre!("share manifest has no entry {old_path:?}"))?
        .path = new_path;
    manifest.entries.sort_by(|a, b| a.path.cmp(&b.path));
    manifest.revision = manifest.revision.saturating_add(1);
    validate_manifest(&manifest)?;
    Ok(manifest)
}
