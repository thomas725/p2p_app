//! Manifest persistence: encode, store, and load share manifests.

use super::owners::{permission_for_share, upgrade_verified_owner_conn};
use super::{
    ApplyStats, Share, ShareManifest, ShareMode, apply_manifest, get_share, manifest_to_json,
    validate_manifest,
};
use crate::generated::models_insertable::NewShareEntry;
use crate::generated::models_queryable::ShareRow;
use crate::generated::schema::{share_entries, shares};
use color_eyre::eyre::{Context as _, eyre};
use diesel::{
    Connection as _, ExpressionMethods as _, OptionalExtension as _, QueryDsl as _,
    RunQueryDsl as _, SelectableHelper as _,
};
use std::path::Path;

/// Encode a validated manifest into the rows and cached JSON used by both
/// [`save_manifest`] and [`accept_submitted_manifest`].
pub(super) fn prepare_manifest_rows(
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
pub(super) fn write_manifest_rows(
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
