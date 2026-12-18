//! Add local/uploaded files to a share manifest.

use super::local_files::resolve_explicit_share_source;
use super::{
    MAX_SHARE_ENTRIES, ShareEntry, ShareManifest, get_share, manifest_matches_share, save_manifest,
    validate_manifest, validate_share_path,
};
use color_eyre::eyre::{Context as _, eyre};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Add explicit local files to the next revision of a share's manifest.
///
/// The caller supplies only local source paths; the share id, cached entries,
/// name and base revision come from the canonical store. A source inside the
/// share's bound folder keeps its relative path, while any other readable
/// regular file is flattened to its basename. Repeated manifest paths collapse
/// with the last source winning, and a basename that collides with an existing
/// entry replaces it. Everything is sorted, validated and committed through
/// [`save_manifest`], so no frontend can smuggle a hand-built manifest.
///
/// Account ownership and the share's grant mode are deliberately not checked
/// here: staging bytes locally is harmless, and the receiving peer still owns
/// the ACL and stale-write decision when the revision is published. OS file
/// ownership is likewise irrelevant — only read access to the chosen bytes
/// matters. Symlinked components and final symlink nodes are rejected by
/// default; `allow_symlinks` is an explicit, user-confirmed override that reads
/// the resolved regular target while still validating the manifest path, entry
/// cap, hash/store and revision bump.
///
/// # Errors
/// Returns an error for an empty selection, an unknown share, a missing or
/// unparseable cached manifest, an unsafe/missing/non-regular source, a
/// manifest over the entry cap, or a DB/blob-store failure.
pub fn add_files_to_share(
    share_id: &str,
    source_paths: &[String],
    allow_symlinks: bool,
) -> color_eyre::Result<ShareManifest> {
    if source_paths.is_empty() {
        return Err(eyre!("no files selected to add"));
    }
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    let mut manifest = match share.manifest.clone() {
        Some(manifest) if manifest_matches_share(&share) => manifest,
        Some(_) => {
            return Err(eyre!(
                "cached manifest revision does not match share revision for {share_id}"
            ));
        }
        None if share.revision == 0 => ShareManifest {
            share_id: share.share_id.clone(),
            name: share.name.clone(),
            revision: 0,
            entries: Vec::new(),
        },
        None => {
            return Err(eyre!(
                "cached manifest is missing while share revision is {}",
                share.revision
            ));
        }
    };
    manifest.share_id = share_id.to_string();
    manifest.name.clone_from(&share.name);

    let mut sources = BTreeMap::new();
    for source in source_paths {
        let (relative, candidate) = resolve_explicit_share_source(&share, source, allow_symlinks)?;
        sources.insert(relative, candidate);
    }

    let existing: BTreeSet<String> = manifest
        .entries
        .iter()
        .map(|entry| entry.path.clone())
        .collect();
    let new_paths = sources
        .keys()
        .filter(|path| !existing.contains(path.as_str()))
        .count();
    if existing.len().saturating_add(new_paths) > MAX_SHARE_ENTRIES {
        return Err(eyre!(
            "share manifest would exceed {MAX_SHARE_ENTRIES} files"
        ));
    }

    let mut additions = Vec::with_capacity(sources.len());
    for (relative, candidate) in sources {
        let bytes = std::fs::read(&candidate)
            .wrap_err_with(|| format!("failed to read share source {}", candidate.display()))?;
        let name = Path::new(&relative)
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| eyre!("share file path has no usable name: {relative}"))?;
        let stored_name =
            validate_share_path(name).map_err(|error| eyre!("invalid share file name: {error}"))?;
        let attachment = crate::files::store_outgoing_bytes(&stored_name, &bytes)?;
        if attachment.name != stored_name {
            return Err(eyre!(
                "stored share file name {:?} does not match selected path {:?}",
                attachment.name,
                relative
            ));
        }
        additions.push(ShareEntry::new(
            relative,
            attachment.file_id,
            attachment.size,
            attachment.mime,
        ));
    }

    let mut by_path: BTreeMap<String, ShareEntry> = std::mem::take(&mut manifest.entries)
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect();
    for entry in additions {
        by_path.insert(entry.path.clone(), entry);
    }
    manifest.entries = by_path.into_values().collect();
    manifest.entries.sort_by(|a, b| a.path.cmp(&b.path));
    manifest.revision = manifest.revision.saturating_add(1);
    validate_manifest(&manifest)?;
    save_manifest(share_id, &manifest)?;
    Ok(manifest)
}

/// Add an already-stored (uploaded) file to a share's manifest.
///
/// Web clients cannot read server-local paths, so they upload bytes first
/// (`POST /api/upload` -> `file_id`) and then attach the resulting descriptor
/// to a share through this function. The blob must already exist in the store;
/// its content address is verified against the stored bytes before the manifest
/// is bumped, so a client cannot reference a blob it never uploaded.
///
/// # Errors
/// Returns an error for an unknown share, a missing/corrupt cached manifest, an
/// unsafe path, a manifest over the entry cap, or a DB/blob-store failure.
pub fn add_uploaded_file_to_share(
    share_id: &str,
    file_id: &str,
    path: &str,
    mime: Option<String>,
) -> color_eyre::Result<ShareManifest> {
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    let path =
        validate_share_path(path).map_err(|error| eyre!("invalid share file path: {error}"))?;
    // Verify the blob exists and its hash matches before touching the manifest.
    let blob = crate::files::store_path_for(file_id)?;
    let bytes = std::fs::read(&blob).wrap_err("failed to read share blob")?;
    if crate::files::hash_bytes(&bytes) != file_id {
        return Err(eyre!("share blob {file_id} failed its hash check"));
    }
    let mut manifest = match share.manifest.clone() {
        Some(manifest) if manifest_matches_share(&share) => manifest,
        Some(_) => {
            return Err(eyre!(
                "cached manifest revision does not match share revision for {share_id}"
            ));
        }
        None if share.revision == 0 => ShareManifest {
            share_id: share.share_id.clone(),
            name: share.name.clone(),
            revision: 0,
            entries: Vec::new(),
        },
        None => {
            return Err(eyre!(
                "cached manifest is missing while share revision is {}",
                share.revision
            ));
        }
    };
    manifest.share_id = share_id.to_string();
    manifest.name.clone_from(&share.name);

    let entry = ShareEntry::new(
        path.clone(),
        file_id.to_string(),
        u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        mime,
    );
    let mut by_path: BTreeMap<String, ShareEntry> = std::mem::take(&mut manifest.entries)
        .into_iter()
        .map(|e| (e.path.clone(), e))
        .collect();
    by_path.insert(path, entry);
    manifest.entries = by_path.into_values().collect();
    manifest.entries.sort_by(|a, b| a.path.cmp(&b.path));
    if manifest.entries.len() > MAX_SHARE_ENTRIES {
        return Err(eyre!("share manifest exceeds the entry cap"));
    }
    manifest.revision = manifest.revision.saturating_add(1);
    validate_manifest(&manifest)?;
    save_manifest(share_id, &manifest)?;
    Ok(manifest)
}
