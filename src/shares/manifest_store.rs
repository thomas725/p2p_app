//! Manifest persistence: encode, store, and load share manifests.

use super::{ShareManifest, get_share, manifest_to_json, validate_manifest};
use crate::generated::models_insertable::NewShareEntry;
use crate::generated::schema::{share_entries, shares};
use color_eyre::eyre::{Context as _, eyre};
use diesel::{
    Connection as _, ExpressionMethods as _, OptionalExtension as _, QueryDsl as _,
    RunQueryDsl as _,
};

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
