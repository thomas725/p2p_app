//! Folder snapshot and manifest application.

use super::local_files::{install_share_file, resolve_share_path};
use super::{
    ApplyStats, ShareManifest, get_share, save_manifest, snapshot_tree, validate_manifest,
    validate_share_path,
};
use color_eyre::eyre::{WrapErr as _, eyre};
use std::collections::BTreeSet;
use std::path::Path;

/// Snapshot a bound folder into the next revision of a share's manifest.
///
/// The folder walk and blob writes live in [`snapshot_tree`]; this helper owns
/// the version bump and the canonical store write so every frontend produces
/// the same manifest shape. A root that does not match the share's binding is
/// still accepted here — the caller decides which folder to snapshot, while
/// `snapshot_tree` enforces path and blob safety.
///
/// # Errors
/// Returns an error for an unknown share, an unreadable tree, or a DB failure.
pub fn snapshot_share(share_id: &str, root: &Path) -> color_eyre::Result<ShareManifest> {
    let entries = snapshot_tree(root)?;
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    let manifest = ShareManifest {
        share_id: share_id.to_string(),
        name: share.name,
        revision: share.revision.saturating_add(1),
        entries,
    };
    save_manifest(share_id, &manifest)?;
    Ok(manifest)
}

/// Apply a manifest to the bound local folder, writing all blobs and removing
/// files that the previous manifest tracked but the new one no longer does.
///
/// This is the only path that mutates a synced local folder. Every write goes
/// through the canonical path validator (no absolute paths, no `..`, no symlinks), and
/// a blob's bytes are re-hashed before they are written.
///
/// # Errors
/// Returns an error if the manifest is invalid, the root is unusable, a blob is
/// missing/corrupt, or a filesystem operation fails.
pub fn apply_manifest(
    share_id: &str,
    root: &Path,
    previous: Option<&ShareManifest>,
    next: &ShareManifest,
) -> color_eyre::Result<ApplyStats> {
    validate_manifest(next)?;
    if next.share_id != share_id {
        return Err(eyre!("manifest id does not match the share"));
    }
    std::fs::create_dir_all(root)
        .wrap_err_with(|| format!("failed to create share root {}", root.display()))?;

    let next_paths: BTreeSet<&str> = next
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    let mut stats = ApplyStats::default();
    if let Some(previous) = previous {
        let mut removed_paths: BTreeSet<String> = BTreeSet::new();
        for entry in &previous.entries {
            if let Ok(path) = validate_share_path(&entry.path)
                && !next_paths.contains(path.as_str())
            {
                removed_paths.insert(path);
            }
        }
        for path in removed_paths {
            let target = resolve_share_path(root, &path)?;
            match std::fs::symlink_metadata(&target) {
                Ok(metadata) if metadata.file_type().is_file() => {
                    std::fs::remove_file(&target).wrap_err_with(|| {
                        format!("failed to remove share file {}", target.display())
                    })?;
                    stats.removed = stats.removed.saturating_add(1);
                }
                Ok(_) => {
                    return Err(eyre!(
                        "refusing to remove non-regular share file {}",
                        target.display()
                    ));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error).wrap_err("failed to inspect share file"),
            }
        }
    }

    for entry in &next.entries {
        let target = resolve_share_path(root, &entry.path)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).wrap_err_with(|| {
                format!("failed to create share directory {}", parent.display())
            })?;
        }
        let blob = crate::files::store_path_for(&entry.file_id)?;
        let bytes = std::fs::read(&blob)
            .wrap_err_with(|| format!("failed to read share blob {}", blob.display()))?;
        if crate::files::hash_bytes(&bytes) != entry.file_id {
            return Err(eyre!("share blob {} failed its hash check", entry.file_id));
        }
        install_share_file(&target, &bytes)?;
        stats.written = stats.written.saturating_add(1);
    }
    Ok(stats)
}
