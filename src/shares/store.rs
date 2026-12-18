//! Share store CRUD: create, lookup, list, and visibility/root updates.

use super::owners::effective_public_write;
use super::{Share, ShareKind, validate_share_name, validate_share_root};
use crate::generated::models_insertable::NewShare;
use crate::generated::models_queryable::ShareRow;
use crate::generated::schema::{share_entries, share_grants, shares};
use color_eyre::eyre::{Context as _, eyre};
use diesel::{
    Connection as _, ExpressionMethods as _, OptionalExtension as _, QueryDsl as _,
    RunQueryDsl as _, SelectableHelper as _,
};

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
pub(super) fn get_share_conn(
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
    super::apply::abandon_pending_for_share(share_id);
    Ok(())
}
