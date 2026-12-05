//! Path validation and local-filesystem operations for shares, split out of
//! [`super`] so the store/ACL logic stays readable.
//!
//! Every manifest path is validated here before it can be stored or applied,
//! and every resolved component is checked for symlinks, so a hostile manifest
//! can neither escape the bound root nor read bytes through a link the operator
//! never saw. Snapshot/install helpers keep the filesystem work (blob store
//! writes, staged renames) in one place; `super::apply_manifest` still owns the
//! revision/removal policy.

use super::{
    MAX_SHARE_ENTRIES, MAX_SHARE_NAME_LEN, MAX_SHARE_PATH_LEN, Share, ShareEntry, ShareManifest,
};
use color_eyre::eyre::{Context, eyre};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// Validate and normalise a share display name.
///
/// # Errors
/// Returns an error for empty, oversized, or control-character names.
pub fn validate_share_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("share name must not be empty".to_string());
    }
    if trimmed.chars().count() > MAX_SHARE_NAME_LEN {
        return Err(format!(
            "share name too long (max {MAX_SHARE_NAME_LEN} characters)"
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err("share name must not contain control characters".to_string());
    }
    Ok(trimmed.to_string())
}

/// Validate a relative path from a share manifest and return its canonical
/// forward-slash form. Absolute paths, `.`/`..` components, backslashes,
/// colons, control characters, and empty segments are rejected.
///
/// # Errors
/// Returns a human-readable reason the path is unsafe.
pub fn validate_share_path(path: &str) -> Result<String, String> {
    if path.is_empty() || path.len() > MAX_SHARE_PATH_LEN {
        return Err("share path is empty or too long".to_string());
    }
    if path.contains('\\') || path.contains(':') || path.chars().any(char::is_control) {
        return Err("share path contains forbidden characters".to_string());
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("share path must name a file".to_string());
    }
    let mut parts: Vec<String> = Vec::new();
    for part in trimmed.split('/') {
        match part {
            "" | "." | ".." => return Err(format!("invalid path component: {part:?}")),
            value => parts.push(value.to_string()),
        }
    }
    Ok(parts.join("/"))
}

/// Validate a real local directory chosen as a share root.
///
/// A share root is the one place a remote manifest is allowed to write, so a
/// missing path or a non-directory (including a symlink to a file) is rejected
/// before it can reach the store. The canonical absolute path is returned so
/// later resolves do not depend on the process working directory or follow a
/// different symlink. A symlink to a directory resolves to that real directory
/// and is accepted.
///
/// # Errors
/// Returns an error if the path cannot be resolved or is not a directory.
pub fn validate_share_root(root: &str) -> color_eyre::Result<String> {
    let canonical = Path::new(root)
        .canonicalize()
        .wrap_err_with(|| format!("share root does not exist: {root}"))?;
    if !canonical.is_dir() {
        return Err(eyre!("share root is not a directory: {root}"));
    }
    Ok(canonical.to_string_lossy().into_owned())
}

/// Resolve a validated relative path under `root`, rejecting any symlink in
/// the traversed components. The returned path is absolute because `root` is
/// canonicalised first.
///
/// # Errors
/// Returns an error if the path is invalid, `root` cannot be canonicalised, or
/// a component is a symlink.
pub(super) fn resolve_share_path(root: &Path, relative: &str) -> color_eyre::Result<PathBuf> {
    let normalized = validate_share_path(relative).map_err(|error| eyre!("{error}"))?;
    let root_canonical = root
        .canonicalize()
        .wrap_err_with(|| format!("failed to resolve share root {}", root.display()))?;
    let mut candidate = root_canonical;
    for component in Path::new(&normalized).components() {
        let Component::Normal(part) = component else {
            return Err(eyre!("invalid share path component: {normalized:?}"));
        };
        candidate.push(part);
        match std::fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(eyre!(
                    "share path traverses a symlink: {}",
                    candidate.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).wrap_err_with(|| {
                    format!("failed to inspect share path {}", candidate.display())
                });
            }
        }
    }
    Ok(candidate)
}

/// Serialize a manifest for the `manifest_json` column.
///
/// Canonical encoder for both the persistence path and tests; unlike the
/// fail-soft reader, a write error must be reported rather than silently
/// dropping the manifest.
///
/// # Errors
/// Returns the `serde_json` error if serialization fails.
pub fn manifest_to_json(manifest: &ShareManifest) -> serde_json::Result<String> {
    serde_json::to_string(manifest)
}

/// Deserialize a manifest from its persisted JSON form.
#[must_use]
pub fn manifest_from_json(json: &str) -> Option<ShareManifest> {
    serde_json::from_str(json).ok()
}

/// Validate every path, size, content address and the entry cap of a manifest
/// received from a peer before it touches the DB or the filesystem.
///
/// # Errors
/// Returns an error on the first invalid field.
pub fn validate_manifest(manifest: &ShareManifest) -> color_eyre::Result<()> {
    if manifest.share_id.is_empty() {
        return Err(eyre!("share manifest has no id"));
    }
    validate_share_name(&manifest.name).map_err(|error| eyre!("{error}"))?;
    if manifest.entries.len() > MAX_SHARE_ENTRIES {
        return Err(eyre!(
            "share manifest has {} entries (max {MAX_SHARE_ENTRIES})",
            manifest.entries.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for entry in &manifest.entries {
        let path = validate_share_path(&entry.path).map_err(|error| eyre!("{error}"))?;
        if !seen.insert(path.clone()) {
            return Err(eyre!("duplicate share path: {path:?}"));
        }
        if !crate::files::is_valid_file_id(&entry.file_id) {
            return Err(eyre!("invalid content address in share entry {path:?}"));
        }
        if entry.size > crate::files::MAX_ATTACHMENT_SIZE {
            return Err(eyre!("share entry {path:?} exceeds the file size cap"));
        }
    }
    Ok(())
}

/// Stable marker in symlink-rejection errors so frontends can offer an
/// explicit "share anyway" confirmation without string-parsing heuristics.
pub const SYMLINK_REJECTION_MARKER: &str = "share source contains a symlink";

/// Whether an `add_files_to_share` error was caused by the default symlink
/// safety check. Frontends use this to show a warning and retry with the
/// explicit override.
#[must_use]
pub fn is_symlink_rejection(error: &str) -> bool {
    error.contains(SYMLINK_REJECTION_MARKER)
}

pub(super) fn symlink_rejection(path: impl std::fmt::Display) -> color_eyre::eyre::Report {
    eyre!(
        "{SYMLINK_REJECTION_MARKER}: {path}. Sharing this path may read bytes from outside the apparent folder. Retry only with explicit symlink override after confirmation."
    )
}

/// Reject a source path whose traversed components include a symlink.
///
/// The final node is checked again by the caller for the regular-file rule, but
/// checking every component here is what stops a manifest from publishing bytes
/// reached through a symlinked directory the operator never saw.
pub(super) fn reject_symlink_components(path: &Path) -> color_eyre::Result<()> {
    let mut checked = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => checked.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                checked.pop();
            }
            Component::Normal(part) => {
                checked.push(part);
                match std::fs::symlink_metadata(&checked) {
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        return Err(symlink_rejection(checked.display()));
                    }
                    Ok(_) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(error).wrap_err_with(|| {
                            format!("failed to inspect share source {}", checked.display())
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// Resolve one explicit local source and the manifest path it should occupy.
///
/// Paths inside a share's bound folder keep their relative layout, matching a
/// folder snapshot. Everything else is flattened to its validated basename so
/// an arbitrary file can still be added without binding a folder first. OS file
/// ownership is irrelevant: the process only needs read access. Symlinked
/// components and final symlink nodes are rejected by default; an explicit
/// override permits them after a frontend warning, but the final resolved target
/// must still be a readable regular file and the manifest path must still pass
/// validation.
pub(super) fn resolve_explicit_share_source(
    share: &Share,
    source: &str,
    allow_symlinks: bool,
) -> color_eyre::Result<(String, PathBuf)> {
    let root = share
        .local_root
        .as_deref()
        .and_then(|root| Path::new(root).canonicalize().ok());
    let selected = Path::new(source);
    let candidate = if selected.is_absolute() {
        selected.to_path_buf()
    } else {
        let base = match root.clone() {
            Some(root) => root,
            None => std::env::current_dir().wrap_err("failed to resolve current directory")?,
        };
        base.join(selected)
    };
    if !allow_symlinks {
        reject_symlink_components(&candidate)?;
    }
    let metadata = std::fs::symlink_metadata(&candidate)
        .wrap_err_with(|| format!("share file does not exist: {source}"))?;
    if metadata.file_type().is_symlink() {
        if !allow_symlinks {
            return Err(symlink_rejection(candidate.display().to_string()));
        }
    } else if !metadata.is_file() {
        return Err(eyre!("share file is not a regular file: {source}"));
    }

    let (relative_source, final_target) = if metadata.file_type().is_symlink() {
        let resolved = std::fs::canonicalize(&candidate)
            .wrap_err_with(|| format!("failed to resolve share symlink: {source}"))?;
        let target_meta = std::fs::metadata(&resolved)
            .wrap_err_with(|| format!("share symlink target is not readable: {source}"))?;
        if !target_meta.is_file() {
            return Err(eyre!(
                "share symlink target is not a regular file: {source}"
            ));
        }
        (candidate.as_path(), resolved)
    } else {
        (candidate.as_path(), candidate.clone())
    };

    let relative = root
        .as_ref()
        .and_then(|root| relative_source.strip_prefix(root).ok())
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(|relative| relative.to_string_lossy().into_owned())
        .or_else(|| {
            relative_source
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
        })
        .ok_or_else(|| eyre!("share file has no usable name: {source}"))?;
    let relative = validate_share_path(&relative)
        .map_err(|error| eyre!("invalid share file path: {error}"))?;
    Ok((relative, final_target))
}

/// Snapshot a local directory into the blob store and return its entries.
///
/// Symlinks are skipped (never followed), directories are walked recursively,
/// and every regular file is stored content-addressed via
/// [`crate::files::store_outgoing_bytes`]. The result is sorted by path so two
/// identical trees always produce byte-identical manifests.
///
/// # Errors
/// Returns an error if the root is unreadable, a path is unsafe, the file cap
/// is exceeded, or a blob cannot be stored.
pub fn snapshot_tree(root: &Path) -> color_eyre::Result<Vec<ShareEntry>> {
    let root_canonical = root
        .canonicalize()
        .wrap_err_with(|| format!("failed to resolve share root {}", root.display()))?;
    let mut entries = Vec::new();
    let mut stack = vec![root_canonical.clone()];
    while let Some(dir) = stack.pop() {
        let mut children = Vec::new();
        for item in std::fs::read_dir(&dir)
            .wrap_err_with(|| format!("failed to read share directory {}", dir.display()))?
        {
            let item = item.wrap_err("failed to read share directory entry")?;
            let file_type = item.file_type().wrap_err("failed to inspect share file")?;
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                children.push(item.path());
            } else if file_type.is_file() {
                let path = item.path();
                let relative = path
                    .strip_prefix(&root_canonical)
                    .wrap_err("share file escaped its root")?
                    .to_string_lossy()
                    .into_owned();
                let relative = validate_share_path(&relative).map_err(|error| eyre!("{error}"))?;
                let bytes = std::fs::read(&path)
                    .wrap_err_with(|| format!("failed to read share file {}", path.display()))?;
                let name = Path::new(&relative).file_name().map_or_else(
                    || relative.clone(),
                    |part| part.to_string_lossy().into_owned(),
                );
                let attachment = crate::files::store_outgoing_bytes(&name, &bytes)?;
                entries.push(ShareEntry::new(
                    relative,
                    attachment.file_id,
                    attachment.size,
                    attachment.mime,
                ));
            }
        }
        stack.extend(children);
        if entries.len() > MAX_SHARE_ENTRIES {
            return Err(eyre!("share tree exceeds {MAX_SHARE_ENTRIES} files"));
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

/// Install one blob at `target` through a staged temporary file, so an
/// interrupted write never leaves a half-written tracked file. The staging file
/// is removed on any failure — otherwise a failed rename would strand a `.part`
/// file inside the user's synced folder forever (blob GC only sweeps the blob
/// store, not share roots).
pub(super) fn install_share_file(target: &Path, bytes: &[u8]) -> color_eyre::Result<()> {
    let temp = target.with_extension(format!("{}.part", crate::fmt::gen_msg_id()));
    std::fs::write(&temp, bytes)
        .wrap_err_with(|| format!("failed to stage share file {}", temp.display()))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })?;
    std::fs::rename(&temp, target)
        .wrap_err_with(|| format!("failed to install share file {}", target.display()))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })
}
