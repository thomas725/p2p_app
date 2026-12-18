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

mod apply;
mod local_files;
mod owners;

pub use self::apply::ShareApplyResult;
pub use self::apply::{abandon_pending_from, note_blob_available, queue_apply};
pub use self::owners::{can_read, is_unknown_owner_id, record_verified_owner, unknown_owner_id};
use self::owners::{effective_public_write, permission_for_share, upgrade_verified_owner_conn};
use crate::generated::models_insertable::NewShare;
use crate::generated::models_queryable::{ShareGrantRow, ShareRow};
use crate::generated::schema::{share_entries, share_grants, shares};
use color_eyre::eyre::{Context, eyre};
use diesel::{
    Connection as _, ExpressionMethods, OptionalExtension, QueryDsl, RunQueryDsl as _,
    SelectableHelper as _,
};
pub use local_files::{
    SYMLINK_REJECTION_MARKER, is_symlink_rejection, manifest_from_json, manifest_to_json,
    snapshot_tree, validate_manifest, validate_share_name, validate_share_path,
    validate_share_root,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Maximum number of files in one share manifest. Bounds the wire payload and
/// the work done applying a hostile manifest.
pub const MAX_SHARE_ENTRIES: usize = 10_000;

/// Maximum length of a share display name.
pub const MAX_SHARE_NAME_LEN: usize = 512;

/// Maximum length of a validated relative path.
pub const MAX_SHARE_PATH_LEN: usize = 4096;

/// Maximum length of an ownership claim copied into a local marker.
pub(super) const MAX_OWNER_CLAIM_LEN: usize = 512;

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
pub(super) fn create_share_with_id(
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

mod grants;
pub use grants::{list_all_grants, list_grants, remove_grant, set_grant};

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
    self::apply::abandon_pending_for_share(share_id);
    Ok(())
}

mod manifest_store;
pub use manifest_store::{load_manifest, save_manifest};
use manifest_store::{prepare_manifest_rows, write_manifest_rows};

mod revise;
pub use revise::{manifest_with_deletions, manifest_with_renamed_entry};

mod add_files;
pub use add_files::{add_files_to_share, add_uploaded_file_to_share};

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

mod offer;
pub use offer::{accept_offer, offer_for_share};

mod snapshot;
pub use snapshot::{apply_manifest, snapshot_share};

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

#[cfg(test)]
#[path = "../tests/unit/unit_shares.rs"]
mod tests;
