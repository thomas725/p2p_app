//! File shares and folder sync (share lane).
//!
//! The attachments lane ([`crate::files`], [`crate::file_transfer`]) moves single
//! files. This module builds on the same content-addressed blob store to share
//! a *versioned tree*: a [`ShareManifest`] names every file by its relative path
//! and SHA-256 content address, and the bytes themselves travel over the
//! existing receiver-driven file lane.
//!
//! Invariants that everything here upholds:
//!
//! - **Verified targets only.** Private grants key by `user_id` resolved from a
//!   signed device binding ([`crate::identity::find_user_id_for_peer`]), never
//!   by an ID the requester claims in a payload. Access checks fail *closed*: a
//!   DB error or an unbound peer denies the request.
//! - **Public is opt-in.** A public share is readable by any connected peer
//!   (the swarm handler already gates the blocklist); writes require the share's
//!   explicit `public_write` flag.
//! - **No stale writes.** Each submitted manifest carries its base revision;
//!   [`accept_submitted_manifest`] refuses it unless that revision is still
//!   current, so the writer must refresh and retry instead of silently
//!   overwriting another peer's changes.
//! - **Paths stay inside the bound folder.** Every path is validated before it
//!   is stored or applied, and every resolved component is checked for symlinks,
//!   so a hostile manifest can neither escape the root nor delete files it does
//!   not own. Only files tracked by the previous manifest are ever removed.

use crate::generated::models_insertable::{NewShare, NewShareEntry, NewShareGrant};
use crate::generated::models_queryable::{ShareGrantRow, ShareRow};
use crate::generated::schema::{share_entries, share_grants, shares};
use crate::p2plog_debug;
use color_eyre::eyre::{Context, eyre};
use diesel::{
    Connection as _, ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl as _,
    SelectableHelper as _,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Maximum number of files in one share manifest. Bounds the wire payload and
/// the work done applying a hostile manifest.
pub const MAX_SHARE_ENTRIES: usize = 10_000;

/// Maximum length of a share display name.
pub const MAX_SHARE_NAME_LEN: usize = 512;

/// Maximum length of a validated relative path.
pub const MAX_SHARE_PATH_LEN: usize = 4096;

/// Maximum length of an ownership claim copied into a local marker.
const MAX_OWNER_CLAIM_LEN: usize = 512;

/// Visibility of a share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShareKind {
    /// Only peers whose verified `user_id` holds a grant may access it.
    #[default]
    Private,
    /// Any connected peer may discover and fetch it.
    Public,
}

impl ShareKind {
    /// Wire/DB value (`0` private, `1` public).
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::Private => 0,
            Self::Public => 1,
        }
    }

    /// Parse a stored value; unknown values are treated as private (fail closed).
    #[must_use]
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Public,
            _ => Self::Private,
        }
    }
}

/// Permission a target user holds on a share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShareMode {
    /// May fetch the manifest and blobs, but not submit changes.
    #[default]
    ReadOnly,
    /// May submit a new snapshot based on the current revision.
    ReadWrite,
}

impl ShareMode {
    /// Wire/DB value (`0` read-only, `1` read-write).
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::ReadOnly => 0,
            Self::ReadWrite => 1,
        }
    }

    /// Parse a stored value; unknown values are treated as read-only (fail closed).
    #[must_use]
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::ReadWrite,
            _ => Self::ReadOnly,
        }
    }
}

/// Canonical user-facing label for a share kind (`serde` has no `Display`).
/// Shared by the FRB/web facade and the TUI so both frontends print the same.
#[must_use]
pub const fn kind_label(kind: ShareKind) -> &'static str {
    match kind {
        ShareKind::Private => "private",
        ShareKind::Public => "public",
    }
}

/// Canonical user-facing label for a grant mode.
#[must_use]
pub const fn mode_label(mode: ShareMode) -> &'static str {
    match mode {
        ShareMode::ReadOnly => "readonly",
        ShareMode::ReadWrite => "readwrite",
    }
}

/// One file in a share manifest: a validated relative path plus its content
/// address. The bytes live in the shared blob store, never in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(from = "ShareEntryFields")]
pub struct ShareEntry {
    /// Relative path with forward slashes, e.g. `docs/readme.md`.
    pub path: String,
    /// SHA-256 hex of the file bytes (the `files` table's `file_id`).
    pub file_id: String,
    /// Byte length of the file.
    pub size: u64,
    /// Best-effort MIME type hint.
    pub mime: Option<String>,
    /// Rust-rendered byte size, derived from `size` by [`ShareEntry::new`].
    ///
    /// Both frontends display this label; neither formats bytes itself. It is
    /// skipped on the p2p/stored wire (where `size` is authoritative) and
    /// recomputed on every deserialize boundary, so an older peer's manifest
    /// still renders correctly.
    #[serde(skip)]
    pub size_label: String,
}

impl ShareEntry {
    /// Build an entry, deriving its frontend label from the byte length.
    #[must_use]
    pub fn new(path: String, file_id: String, size: u64, mime: Option<String>) -> Self {
        Self {
            path,
            file_id,
            size,
            mime,
            size_label: crate::files::format_file_size(size),
        }
    }
}

/// Serde view used to rebuild the derived label on every deserialize boundary.
#[derive(Deserialize)]
struct ShareEntryFields {
    #[serde(default)]
    path: String,
    #[serde(default)]
    file_id: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    mime: Option<String>,
}

impl From<ShareEntryFields> for ShareEntry {
    fn from(fields: ShareEntryFields) -> Self {
        Self::new(fields.path, fields.file_id, fields.size, fields.mime)
    }
}

/// A versioned snapshot of a shared tree.
///
/// `revision` is the optimistic-concurrency token: a write is only accepted
/// when the owner's current revision still equals the base this manifest was
/// built from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ShareManifest {
    /// Stable share id shared with peers on the wire.
    pub share_id: String,
    /// Human-readable share name.
    pub name: String,
    /// Monotonically increasing snapshot number.
    pub revision: u64,
    /// Every regular file in the tree, sorted by path.
    pub entries: Vec<ShareEntry>,
}

/// Advertisement sent to peers when a share is published or updated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ShareOffer {
    /// Stable share id used for follow-up manifest requests.
    pub share_id: String,
    /// Human-readable share name.
    pub name: String,
    /// Private (grant-gated) or public.
    pub kind: ShareKind,
    /// Current manifest revision.
    pub revision: u64,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Claimed owner id. The receiver never treats it as verified until Rust
    /// resolves the peer serving the share to that same user id.
    pub owner_user_id: Option<String>,
}

/// One advertised share and the peer that announced it.
///
/// Rows stay distinct per peer/share pair. The owner claim is untrusted here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredShare {
    /// Peer that answered the discovery request.
    pub peer_id: String,
    /// Advertisement as received from that peer.
    pub offer: ShareOffer,
}

impl DiscoveredShare {
    /// Stable identity of a discovery row: one share per announcing peer.
    #[must_use]
    pub fn key(&self) -> (String, String) {
        (self.peer_id.clone(), self.offer.share_id.clone())
    }
}

/// Merge one `share_offered` event into a discovery list.
///
/// The newest announcement replaces the same `(peer_id, share_id)` row. Rows
/// with no share id are ignored because they cannot be accepted or used for a
/// follow-up manifest request.
pub fn merge_discovered_share(
    discovered: &mut Vec<DiscoveredShare>,
    peer_id: String,
    offer: ShareOffer,
) {
    if offer.share_id.is_empty() {
        return;
    }
    if let Some(existing) = discovered
        .iter_mut()
        .find(|row| row.peer_id == peer_id && row.offer.share_id == offer.share_id)
    {
        existing.offer = offer;
        return;
    }
    discovered.push(DiscoveredShare { peer_id, offer });
}

/// Human-readable line a share-lane event leaves in the frontend's share view.
///
/// Both frontends show this verbatim, so the wording lives here rather than in
/// a TUI handler or a Dart string template. The helper stays total: the event
/// dispatcher only routes share variants here, while a direct call with any
/// other event gets an explicit fallback instead of a panic.
#[must_use]
pub fn event_notice(ev: &crate::SwarmEvent) -> String {
    match ev {
        crate::SwarmEvent::ShareOffered { peer_id, offer } => format!(
            "{} offered by {peer_id} ({}, rev {})",
            offer.name, offer.share_id, offer.revision
        ),
        crate::SwarmEvent::ShareUpdated {
            peer_id,
            share_id,
            revision,
            written,
            removed,
        } => format!(
            "{share_id} updated to rev {revision} by {peer_id} ({written} written, {removed} removed)"
        ),
        crate::SwarmEvent::ShareRejected {
            peer_id,
            share_id,
            reason,
        } => format!("{share_id} rejected by {peer_id}: {reason}"),
        other => format!("unexpected share event: {other:?}"),
    }
}

/// One share as the domain layer exposes it (a parsed view of `ShareRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    /// Stable share id shared with peers on the wire.
    pub share_id: String,
    /// Verified user id of the owner.
    pub owner_user_id: String,
    /// Human-readable share name.
    pub name: String,
    /// Private (grant-gated) or public.
    pub kind: ShareKind,
    /// Whether a public share accepts writes.
    pub public_write: bool,
    /// Real local directory bound to this share, if any.
    pub local_root: Option<String>,
    /// Current manifest revision.
    pub revision: u64,
    /// Last accepted manifest, if one has been published.
    pub manifest: Option<ShareManifest>,
}

impl From<ShareRow> for Share {
    fn from(row: ShareRow) -> Self {
        Self {
            share_id: row.share_id,
            owner_user_id: row.owner_user_id,
            name: row.name,
            kind: ShareKind::from_i32(row.kind),
            public_write: row.public_write != 0,
            local_root: row.local_root,
            revision: u64::try_from(row.revision).unwrap_or_default(),
            manifest: row.manifest_json.as_deref().and_then(manifest_from_json),
        }
    }
}

/// True when a share's cached manifest matches its current revision.
///
/// Frontends use this before offering a manifest-based action: a stale
/// snapshot cannot be a safe base revision for a write.
#[must_use]
pub fn manifest_matches_share(share: &Share) -> bool {
    share.manifest.as_ref().is_some_and(|manifest| {
        manifest.share_id == share.share_id && manifest.revision == share.revision
    })
}

/// One target user's grant on a share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareGrant {
    /// Verified target user id.
    pub user_id: String,
    /// Read-only or read-write.
    pub mode: ShareMode,
}

impl From<ShareGrantRow> for ShareGrant {
    fn from(row: ShareGrantRow) -> Self {
        Self {
            user_id: row.user_id,
            mode: ShareMode::from_i32(row.mode),
        }
    }
}

/// Counters from applying a manifest to a bound local folder.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ApplyStats {
    /// Files written (including replacements).
    pub written: usize,
    /// Files removed because the new manifest no longer tracks them.
    pub removed: usize,
}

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
fn resolve_share_path(root: &Path, relative: &str) -> color_eyre::Result<PathBuf> {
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

/// Convert a share into its advertised offer.
///
/// The share row is the authority for id/name/revision even when no manifest has
/// been published yet, so an ownerless remote stub can still be advertised.
#[must_use]
pub fn offer_for(
    share: &Share,
    kind: ShareKind,
    public_write: bool,
    owner_user_id: Option<&str>,
) -> ShareOffer {
    ShareOffer {
        share_id: share.share_id.clone(),
        name: share.name.clone(),
        kind,
        revision: share.revision,
        public_write,
        owner_user_id: owner_user_id.map(str::to_string),
    }
}

/// Prefix of the local-only marker for a share with no verifiable owner.
const UNKNOWN_OWNER_PREFIX: &str = "unknown:share:";
/// Prefix of the local-only marker preserving an unverified ownership claim.
const UNVERIFIED_CLAIM_PREFIX: &str = "unknown:claim:";

/// Owner id recorded when an offer or manifest has no verifiable owner.
///
/// Real account ids are `PeerId` strings (`user_id_from_account_pubkey`), so the
/// namespaced sentinel can never collide with one. It is local bookkeeping
/// only — the owner enforces its own ACL.
#[must_use]
pub fn unknown_owner_id(share_id: &str) -> String {
    format!("{UNKNOWN_OWNER_PREFIX}{share_id}")
}

/// Record an offer's ownership claim without believing it.
///
/// The claim is kept only so [`record_verified_owner`] can later upgrade it
/// when Rust resolves the serving peer to that exact verified user id. No ACL
/// or UI owner check may treat this marker as a real account id.
#[must_use]
fn unverified_claim_id(claimed_owner: &str) -> String {
    format!("{UNVERIFIED_CLAIM_PREFIX}{claimed_owner}")
}

/// Whether an owner id is a local-only marker rather than a verified account id.
///
/// Markers must never leave this install: they identify no verified user, so
/// advertising one would make a peer store a meaningless owner id. Ownership
/// claims on the wire stay `None` until they can be verified.
#[must_use]
pub fn is_unknown_owner_id(owner_user_id: &str) -> bool {
    owner_user_id.starts_with(UNKNOWN_OWNER_PREFIX)
        || owner_user_id.starts_with(UNVERIFIED_CLAIM_PREFIX)
}

/// Upgrade a local unverified claim when Rust resolves a peer to that user.
///
/// The conditional update matches only the exact marker for `verified_owner`,
/// so a wrong claim, a no-claim sentinel, and a locally owned row are all
/// no-ops. Returns whether a marker was replaced.
fn upgrade_verified_owner_conn(
    conn: &mut diesel::SqliteConnection,
    share_id: &str,
    verified_owner: Option<&str>,
) -> color_eyre::Result<bool> {
    let Some(verified_owner) =
        verified_owner.filter(|owner| !owner.is_empty() && !is_unknown_owner_id(owner))
    else {
        return Ok(false);
    };
    let changed = diesel::update(
        shares::table
            .filter(shares::share_id.eq(share_id))
            .filter(shares::owner_user_id.eq(unverified_claim_id(verified_owner))),
    )
    .set(shares::owner_user_id.eq(verified_owner))
    .execute(conn)
    .wrap_err("failed to record verified share owner")?;
    Ok(changed > 0)
}

/// Learn a share's verified owner from a Rust-resolved peer identity.
///
/// Real owners are recorded only when the row still carries the exact marker
/// created from their claim. This keeps an offer's claimed id from ever being
/// treated as verified while still letting a legitimate owner publish or serve
/// a manifest to a mirror that accepted the offer first.
///
/// # Errors
/// Returns an error if the DB update fails.
pub fn record_verified_owner(
    share_id: &str,
    verified_owner: Option<&str>,
) -> color_eyre::Result<bool> {
    let conn = &mut crate::sqlite_connect()?;
    upgrade_verified_owner_conn(conn, share_id, verified_owner)
}

/// `public_write` is meaningful only for public shares. Normalising it at the
/// write boundary keeps a private share from ever granting anonymous writes.
#[must_use]
pub const fn effective_public_write(kind: ShareKind, public_write: bool) -> bool {
    matches!(kind, ShareKind::Public) && public_write
}

/// Create a new share row and return its domain view.
///
/// # Errors
/// Returns an error for an invalid name or a DB failure.
pub fn create_share(
    name: &str,
    owner_user_id: &str,
    kind: ShareKind,
    public_write: bool,
    local_root: Option<&str>,
) -> color_eyre::Result<Share> {
    create_share_with_id(
        &crate::fmt::gen_msg_id(),
        name,
        owner_user_id,
        kind,
        public_write,
        local_root,
    )
}

/// Insert a share with an explicit id (used when materialising a remote offer,
/// whose id is chosen by the owner and must survive verbatim).
fn create_share_with_id(
    share_id: &str,
    name: &str,
    owner_user_id: &str,
    kind: ShareKind,
    public_write: bool,
    local_root: Option<&str>,
) -> color_eyre::Result<Share> {
    let name = validate_share_name(name).map_err(|error| eyre!("{error}"))?;
    let row = NewShare {
        share_id: share_id.to_string(),
        owner_user_id: owner_user_id.to_string(),
        name,
        kind: kind.as_i32(),
        public_write: i32::from(effective_public_write(kind, public_write)),
        local_root: local_root.map(str::to_string),
        revision: 0,
        manifest_json: None,
    };
    let conn = &mut crate::sqlite_connect()?;
    diesel::insert_into(shares::table)
        .values(&row)
        .execute(conn)
        .wrap_err("failed to create share")?;
    get_share(share_id)?.ok_or_else(|| eyre!("share vanished after insert"))
}

/// Look up one share by id.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn get_share(share_id: &str) -> color_eyre::Result<Option<Share>> {
    let conn = &mut crate::sqlite_connect()?;
    get_share_conn(conn, share_id)
}

/// Look up one share using an existing connection.
///
/// Keeping the read on the caller's connection lets permission checks inside a
/// write transaction observe the same committed state as the write itself.
fn get_share_conn(
    conn: &mut diesel::SqliteConnection,
    share_id: &str,
) -> color_eyre::Result<Option<Share>> {
    let row = shares::table
        .filter(shares::share_id.eq(share_id))
        .select(ShareRow::as_select())
        .first::<ShareRow>(conn)
        .optional()
        .wrap_err("failed to load share")?;
    Ok(row.map(Share::from))
}

/// List every share known to this install (owned and accepted).
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn list_shares() -> color_eyre::Result<Vec<Share>> {
    let conn = &mut crate::sqlite_connect()?;
    let rows = shares::table
        .select(ShareRow::as_select())
        .load::<ShareRow>(conn)
        .wrap_err("failed to list shares")?;
    Ok(rows.into_iter().map(Share::from).collect())
}

/// Bind (or clear) the real local directory backing a share.
///
/// # Errors
/// Returns an error if the share is unknown or the DB update fails.
pub fn set_local_root(share_id: &str, local_root: Option<&str>) -> color_eyre::Result<()> {
    let local_root = local_root.map(validate_share_root).transpose()?;
    let conn = &mut crate::sqlite_connect()?;
    let changed = diesel::update(shares::table.filter(shares::share_id.eq(share_id)))
        .set(shares::local_root.eq(local_root.as_deref()))
        .execute(conn)
        .wrap_err("failed to set share root")?;
    if changed == 0 {
        return Err(eyre!("unknown share: {share_id}"));
    }
    Ok(())
}

/// Change a locally owned share's visibility and public-write flag.
///
/// `expected_owner_user_id` is supplied by the caller's resolved local user so
/// accepted peer shares cannot be reclassified by this install. `public_write`
/// is normalised through [`effective_public_write`], making anonymous writes
/// impossible on a private share.
///
/// # Errors
/// Returns an error if the share is unknown, not owned by the caller, or the
/// DB write fails.
pub fn set_visibility(
    share_id: &str,
    expected_owner_user_id: &str,
    kind: ShareKind,
    public_write: bool,
) -> color_eyre::Result<Share> {
    let mut share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    if share.owner_user_id != expected_owner_user_id {
        return Err(eyre!("share is not owned by the local user"));
    }
    let public_write = effective_public_write(kind, public_write);
    let conn = &mut crate::sqlite_connect()?;
    diesel::update(shares::table.filter(shares::share_id.eq(share_id)))
        .set((
            shares::kind.eq(kind.as_i32()),
            shares::public_write.eq(i32::from(public_write)),
        ))
        .execute(conn)
        .wrap_err("failed to set share visibility")?;
    share.kind = kind;
    share.public_write = public_write;
    Ok(share)
}

/// Set a target user's grant on a private share (upsert).
///
/// # Errors
/// Returns an error if the share is unknown or the DB write fails.
pub fn set_grant(share_id: &str, user_id: &str, mode: ShareMode) -> color_eyre::Result<()> {
    if get_share(share_id)?.is_none() {
        return Err(eyre!("unknown share: {share_id}"));
    }
    let grant = NewShareGrant {
        share_id: share_id.to_string(),
        user_id: user_id.to_string(),
        mode: mode.as_i32(),
    };
    let conn = &mut crate::sqlite_connect()?;
    diesel::insert_into(share_grants::table)
        .values(&grant)
        .on_conflict((share_grants::share_id, share_grants::user_id))
        .do_update()
        .set(share_grants::mode.eq(mode.as_i32()))
        .execute(conn)
        .wrap_err("failed to set share grant")?;
    Ok(())
}

/// Remove a target user's grant (a no-op when it does not exist).
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn remove_grant(share_id: &str, user_id: &str) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    diesel::delete(
        share_grants::table
            .filter(share_grants::share_id.eq(share_id))
            .filter(share_grants::user_id.eq(user_id)),
    )
    .execute(conn)
    .wrap_err("failed to remove share grant")?;
    Ok(())
}

/// List all grants on a share.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn list_grants(share_id: &str) -> color_eyre::Result<Vec<ShareGrant>> {
    let conn = &mut crate::sqlite_connect()?;
    let rows = share_grants::table
        .filter(share_grants::share_id.eq(share_id))
        .select(ShareGrantRow::as_select())
        .load::<ShareGrantRow>(conn)
        .wrap_err("failed to list share grants")?;
    Ok(rows.into_iter().map(ShareGrant::from).collect())
}

/// All grants grouped by share id in one query. Read-only frontends render a
/// grant summary for every share, so this avoids one `list_grants` call per
/// share (and its per-call connection).
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn list_all_grants() -> color_eyre::Result<HashMap<String, Vec<ShareGrant>>> {
    let conn = &mut crate::sqlite_connect()?;
    let rows = share_grants::table
        .select(ShareGrantRow::as_select())
        .load::<ShareGrantRow>(conn)
        .wrap_err("failed to list share grants")?;
    let mut by_share: HashMap<String, Vec<ShareGrant>> = HashMap::new();
    for row in rows {
        by_share
            .entry(row.share_id.clone())
            .or_default()
            .push(ShareGrant::from(row));
    }
    Ok(by_share)
}

/// Delete a share and its grants/entries.
///
/// The bound local folder and the content-addressed blobs are left untouched:
/// deleting a share never deletes a user's files. Any in-flight apply for the
/// share is dropped too, so a late blob cannot materialise files for a share
/// that no longer exists.
///
/// # Errors
/// Returns an error if the DB delete fails.
pub fn delete_share(share_id: &str) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    conn.transaction::<(), color_eyre::Report, _>(|conn| {
        diesel::delete(share_entries::table.filter(share_entries::share_id.eq(share_id)))
            .execute(conn)
            .wrap_err("failed to delete share entries")?;
        diesel::delete(share_grants::table.filter(share_grants::share_id.eq(share_id)))
            .execute(conn)
            .wrap_err("failed to delete share grants")?;
        diesel::delete(shares::table.filter(shares::share_id.eq(share_id)))
            .execute(conn)
            .wrap_err("failed to delete share")?;
        Ok(())
    })?;
    abandon_pending_for_share(share_id);
    Ok(())
}

/// Encode a validated manifest into the rows and cached JSON used by both
/// [`save_manifest`] and [`accept_submitted_manifest`].
fn prepare_manifest_rows(
    share_id: &str,
    manifest: &ShareManifest,
) -> color_eyre::Result<(Vec<NewShareEntry>, String, i64)> {
    validate_manifest(manifest)?;
    if manifest.share_id != share_id {
        return Err(eyre!("manifest id does not match the share"));
    }
    let json = manifest_to_json(manifest).wrap_err("failed to encode share manifest")?;
    let revision =
        i64::try_from(manifest.revision).map_err(|_| eyre!("share revision out of range"))?;
    let entries = manifest
        .entries
        .iter()
        .map(|entry| NewShareEntry {
            share_id: share_id.to_string(),
            path: entry.path.clone(),
            file_id: entry.file_id.clone(),
            size: i64::try_from(entry.size).unwrap_or(i64::MAX),
            mime: entry.mime.clone(),
        })
        .collect();
    Ok((entries, json, revision))
}

/// Replace a share's entry rows, revision and cached JSON inside an open
/// transaction. The share row must already exist (the FK requires it).
fn write_manifest_rows(
    conn: &mut diesel::SqliteConnection,
    share_id: &str,
    entries: &[NewShareEntry],
    json: &str,
    revision: i64,
) -> color_eyre::Result<()> {
    diesel::delete(share_entries::table.filter(share_entries::share_id.eq(share_id)))
        .execute(conn)
        .wrap_err("failed to clear old share entries")?;
    for entry in entries {
        diesel::insert_into(share_entries::table)
            .values(entry)
            .execute(conn)
            .wrap_err("failed to insert share entry")?;
    }
    diesel::update(shares::table.filter(shares::share_id.eq(share_id)))
        .set((
            shares::revision.eq(revision),
            shares::manifest_json.eq(Some(json)),
            shares::updated_at.eq(chrono::Utc::now().naive_utc()),
        ))
        .execute(conn)
        .wrap_err("failed to update share manifest")?;
    Ok(())
}

/// Persist a received manifest: replace the entry rows, bump the revision and
/// refresh the cached JSON.
///
/// The share must exist and the manifest revision must not move backwards — a
/// replayed or stale peer response must never roll local state back. An equal
/// revision is accepted only as an idempotent re-fetch of the cached manifest:
/// when cached JSON exists it must be byte-identical to this manifest.
///
/// # Errors
/// Returns an error for an invalid/mismatched manifest, an unknown share, a
/// rollback or same-revision conflict, or a DB failure.
pub fn save_manifest(share_id: &str, manifest: &ShareManifest) -> color_eyre::Result<()> {
    let (entries, json, revision) = prepare_manifest_rows(share_id, manifest)?;
    let conn = &mut crate::sqlite_connect()?;
    conn.transaction::<(), color_eyre::Report, _>(|conn| {
        let current: Option<(i64, Option<String>)> = shares::table
            .filter(shares::share_id.eq(share_id))
            .select((shares::revision, shares::manifest_json))
            .first(conn)
            .optional()
            .wrap_err("failed to check share revision")?;
        let (current, cached_json) = current.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
        if revision < current {
            return Err(eyre!(
                "manifest revision {revision} would roll back share {share_id} (current {current})"
            ));
        }
        if revision == current
            && cached_json
                .as_deref()
                .is_some_and(|cached| cached != json.as_str())
        {
            return Err(eyre!(
                "manifest revision {revision} conflicts with cached content for share {share_id}"
            ));
        }
        write_manifest_rows(conn, share_id, &entries, &json, revision)
    })
}

/// Load a share's current manifest from its cached JSON.
///
/// # Errors
/// Returns an error if the share is unknown or its cached JSON is corrupt.
pub fn load_manifest(share_id: &str) -> color_eyre::Result<ShareManifest> {
    let share = get_share(share_id)?.ok_or_else(|| eyre!("unknown share: {share_id}"))?;
    share
        .manifest
        .ok_or_else(|| eyre!("share {share_id} has no published manifest"))
}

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

fn symlink_rejection(path: impl std::fmt::Display) -> color_eyre::eyre::Report {
    eyre!(
        "{SYMLINK_REJECTION_MARKER}: {path}. Sharing this path may read bytes from outside the apparent folder. Retry only with explicit symlink override after confirmation."
    )
}

/// Reject a source path whose traversed components include a symlink.
///
/// The final node is checked again by the caller for the regular-file rule, but
/// checking every component here is what stops a manifest from publishing bytes
/// reached through a symlinked directory the operator never saw.
fn reject_symlink_components(path: &Path) -> color_eyre::Result<()> {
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
fn resolve_explicit_share_source(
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

/// Content addresses referenced by any live share. Used by attachment GC so a
/// manifest's blobs are never swept as orphans.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn referenced_file_ids() -> color_eyre::Result<std::collections::HashSet<String>> {
    use diesel::QueryDsl as _;
    use diesel::RunQueryDsl as _;
    let conn = &mut crate::sqlite_connect()?;
    let ids = share_entries::table
        .select(share_entries::file_id)
        .load::<String>(conn)
        .wrap_err("failed to scan share entries")?;
    Ok(ids.into_iter().collect())
}

/// Effective permission for a requester peer on a loaded share, resolved on
/// `conn`, or `None` when denied.
///
/// Fail closed everywhere: an unbound peer, unknown enum value, or any DB error
/// yields `None`. Passing the caller's connection lets a write transaction see
/// the same grant state it is about to commit alongside.
fn permission_for_share(
    conn: &mut diesel::SqliteConnection,
    share: &Share,
    peer_id: &str,
) -> Option<ShareMode> {
    let requester = crate::identity::find_user_id_for_peer_conn(conn, peer_id).ok()?;
    if !is_unknown_owner_id(&share.owner_user_id)
        && requester.as_deref() == Some(share.owner_user_id.as_str())
    {
        return Some(ShareMode::ReadWrite);
    }
    if share.kind == ShareKind::Public {
        return Some(if share.public_write {
            ShareMode::ReadWrite
        } else {
            ShareMode::ReadOnly
        });
    }
    let mode = share_grants::table
        .filter(share_grants::share_id.eq(&share.share_id))
        .filter(share_grants::user_id.eq(requester?))
        .select(share_grants::mode)
        .first::<i32>(conn)
        .optional()
        .ok()??;
    Some(ShareMode::from_i32(mode))
}

/// Effective permission for a requester peer on a share, or `None` when denied.
fn permission_for(share_id: &str, peer_id: &str) -> Option<ShareMode> {
    let conn = &mut crate::sqlite_connect().ok()?;
    let share = get_share_conn(conn, share_id).ok()??;
    permission_for_share(conn, &share, peer_id)
}

/// Whether `peer_id` may fetch this share (manifest plus blobs).
#[must_use]
pub fn can_read(share_id: &str, peer_id: &str) -> bool {
    permission_for(share_id, peer_id).is_some()
}

/// Build an offer for a share, or `None` if the share is unknown.
///
/// # Errors
/// Returns an error if the DB query fails.
pub fn offer_for_share(share_id: &str) -> color_eyre::Result<Option<ShareOffer>> {
    let Some(share) = get_share(share_id)? else {
        return Ok(None);
    };
    let owner =
        (!is_unknown_owner_id(&share.owner_user_id)).then_some(share.owner_user_id.as_str());
    Ok(Some(offer_for(
        &share,
        share.kind,
        share.public_write,
        owner,
    )))
}

/// Materialise a received offer as a local share row.
///
/// The row gives a later manifest request somewhere to land. Calls are
/// idempotent by `share_id`. An offer is untrusted (it came from a peer): for a
/// share we own, have bound to a folder, or already hold a manifest for, it is
/// a no-op — it can never rewrite our ACL, root or revision. For a bare remote
/// stub, only the display name is refreshed, and a legacy raw owner claim is
/// demoted to the local unverified marker.
///
/// # Errors
/// Returns an error if the offer is invalid or the DB write fails.
pub fn accept_offer(offer: &ShareOffer, local_root: Option<&str>) -> color_eyre::Result<Share> {
    let name = validate_share_name(&offer.name).map_err(|error| eyre!("{error}"))?;
    if offer.share_id.is_empty() {
        return Err(eyre!("share offer has no id"));
    }
    if let Some(existing) = get_share(&offer.share_id)? {
        let locally_owned = crate::identity::my_user_id()
            .ok()
            .flatten()
            .is_some_and(|id| id == existing.owner_user_id);
        if existing.local_root.is_some() || existing.manifest.is_some() || locally_owned {
            return Ok(existing);
        }
        // A pure remote stub: refresh only cosmetic fields. Never trust the
        // offered owner; normalise any legacy raw claim to the local marker.
        let owner_user_id = if is_unknown_owner_id(&existing.owner_user_id) {
            existing.owner_user_id.clone()
        } else {
            unverified_claim_id(&existing.owner_user_id)
        };
        let conn = &mut crate::sqlite_connect()?;
        diesel::update(shares::table.filter(shares::share_id.eq(&offer.share_id)))
            .set((
                shares::name.eq(&name),
                shares::owner_user_id.eq(&owner_user_id),
                shares::updated_at.eq(chrono::Utc::now().naive_utc()),
            ))
            .execute(conn)
            .wrap_err("failed to refresh share offer")?;
        return Ok(Share {
            owner_user_id,
            name,
            ..existing
        });
    }
    let owner_user_id = offer
        .owner_user_id
        .as_deref()
        .filter(|claim| {
            !claim.is_empty() && claim.len() <= MAX_OWNER_CLAIM_LEN && !is_unknown_owner_id(claim)
        })
        .map_or_else(|| unknown_owner_id(&offer.share_id), unverified_claim_id);
    create_share_with_id(
        &offer.share_id,
        &name,
        &owner_user_id,
        offer.kind,
        offer.public_write,
        local_root,
    )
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

/// Install one blob at `target` through a staged temporary file, so an
/// interrupted write never leaves a half-written tracked file. The staging file
/// is removed on any failure — otherwise a failed rename would strand a `.part`
/// file inside the user's synced folder forever (blob GC only sweeps the blob
/// store, not share roots).
fn install_share_file(target: &Path, bytes: &[u8]) -> color_eyre::Result<()> {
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

/// Accept a submitted snapshot after checking permission and the base revision.
/// On success the manifest is persisted and applied to the share's bound local
/// folder (when one is set).
///
/// The permission check and the base-revision check plus the write happen in a
/// single transaction, so a concurrent submit cannot slip between them and two
/// writers cannot both claim the same base. The folder is applied only after
/// the DB commit succeeds — never before a potentially failing write.
///
/// # Errors
/// Returns an error when the ACL denies the write, the revision is stale, the
/// manifest is invalid, or persistence/application fails.
pub fn accept_submitted_manifest(
    share_id: &str,
    peer_id: &str,
    base_revision: u64,
    manifest: &ShareManifest,
) -> color_eyre::Result<ApplyStats> {
    if manifest.share_id != share_id {
        return Err(eyre!("manifest id does not match the share"));
    }
    let next_revision = base_revision.saturating_add(1);
    let mut next = manifest.clone();
    next.revision = next_revision;
    let (entries, json, revision) = prepare_manifest_rows(share_id, &next)?;

    // Atomic check-and-write: resolve the ACL and verify the base revision on
    // the same connection that persists the new manifest. A grant revoked
    // concurrently with this submission is therefore visible before the write.
    let (previous, local_root) = {
        let conn = &mut crate::sqlite_connect()?;
        conn.transaction::<(Option<ShareManifest>, Option<String>), color_eyre::Report, _>(
            |conn| {
                // A real owner may be publishing to a mirror that stored their
                // offer before either side could verify the claim. Resolve the
                // connection's user first and upgrade that exact claim inside
                // the same transaction as the ACL and revision checks.
                let requester = crate::identity::find_user_id_for_peer_conn(conn, peer_id)?;
                upgrade_verified_owner_conn(conn, share_id, requester.as_deref())?;
                let share = shares::table
                    .filter(shares::share_id.eq(share_id))
                    .select(ShareRow::as_select())
                    .first::<ShareRow>(conn)
                    .optional()
                    .wrap_err("failed to load share")?
                    .ok_or_else(|| eyre!("unknown share: {share_id}"))?;
                let share = Share::from(share);
                if permission_for_share(conn, &share, peer_id) != Some(ShareMode::ReadWrite) {
                    return Err(eyre!("peer {peer_id} may not write share {share_id}"));
                }
                let expected = share.revision;
                if base_revision != expected {
                    return Err(eyre!(
                        "stale share revision {base_revision} (current {expected})"
                    ));
                }
                write_manifest_rows(conn, share_id, &entries, &json, revision)?;
                Ok((share.manifest, share.local_root))
            },
        )?
    };

    // The manifest is durable now; apply it to the bound folder if there is one.
    local_root.map_or_else(
        || Ok(ApplyStats::default()),
        |root| apply_manifest(share_id, Path::new(&root), previous.as_ref(), &next),
    )
}

/// A manifest waiting for the blobs it references to finish downloading.
struct PendingApply {
    /// Peer that served the manifest (and is serving its blobs).
    peer_id: String,
    /// Manifest we were on before this one, for safe deletion tracking.
    previous: Option<ShareManifest>,
    /// Manifest to apply once every blob is present.
    manifest: ShareManifest,
    /// Content addresses still missing from the local store.
    missing: BTreeSet<String>,
}

fn pending_applies() -> &'static Mutex<BTreeMap<String, PendingApply>> {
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
fn apply_ready(apply: PendingApply) -> Option<ShareApplyResult> {
    let (root, current_revision) = get_share(&apply.manifest.share_id)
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
fn abandon_pending_for_share(share_id: &str) {
    let mut pending = pending_applies()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    pending.remove(share_id);
}

#[cfg(test)]
#[path = "../tests/unit/unit_shares.rs"]
mod tests;
