//! Group membership tracking.

use super::group_members;
use crate::generated::models_insertable::NewGroupMember;
use color_eyre::eyre::Context as _;
use diesel::{
    ExpressionMethods as _, QueryDsl as _, RunQueryDsl as _,
    dsl::{count, insert_into},
};

/// Record `peer_id` as a participant in a group (idempotent; public groups
/// discover members from traffic).
///
/// # Errors
/// Returns an error if the database operation fails.
pub fn record_group_member(group_id: &str, peer_id: &str) -> color_eyre::Result<()> {
    let conn = &mut crate::sqlite_connect()?;
    insert_into(group_members::table)
        .values(NewGroupMember {
            group_id: group_id.to_string(),
            peer_id: peer_id.to_string(),
        })
        .on_conflict((group_members::group_id, group_members::peer_id))
        .do_nothing()
        .execute(conn)?;
    Ok(())
}

/// Number of peers seen in a group.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_group_member_count(group_id: &str) -> color_eyre::Result<i64> {
    let conn = &mut crate::sqlite_connect()?;
    group_members::table
        .filter(group_members::group_id.eq(group_id))
        .count()
        .get_result(conn)
        .wrap_err("failed to count group members")
}

/// Whether the local peer is a member of the given group.
///
/// # Errors
/// Returns an error if the database query fails.
pub fn is_group_member(group_id: &str, peer_id: &str) -> color_eyre::Result<bool> {
    let conn = &mut crate::sqlite_connect()?;
    let count: i64 = group_members::table
        .filter(group_members::group_id.eq(group_id))
        .filter(group_members::peer_id.eq(peer_id))
        .count()
        .get_result(conn)
        .wrap_err("failed to check group membership")?;
    Ok(count > 0)
}

/// Member counts for every group (for list views).
///
/// # Errors
/// Returns an error if the database query fails.
pub fn get_all_group_member_counts() -> color_eyre::Result<std::collections::HashMap<String, i64>> {
    let conn = &mut crate::sqlite_connect()?;
    let total: i64 = group_members::table.count().get_result(conn)?;
    if total == 0 {
        return Ok(std::collections::HashMap::new());
    }
    let rows: Vec<(String, i64)> = group_members::table
        .group_by(group_members::group_id)
        .select((group_members::group_id, count(group_members::group_id)))
        .load(conn)?;
    Ok(rows.into_iter().collect())
}
