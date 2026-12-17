//! Share grant CRUD.

use super::{ShareGrant, ShareMode, get_share};
use crate::generated::models_insertable::NewShareGrant;
use crate::generated::models_queryable::ShareGrantRow;
use crate::generated::schema::share_grants;
use color_eyre::eyre::{Context as _, eyre};
use diesel::{ExpressionMethods as _, QueryDsl as _, RunQueryDsl as _, SelectableHelper as _};
use std::collections::HashMap;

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
