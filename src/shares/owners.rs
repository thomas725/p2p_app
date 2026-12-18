//! Share ownership claims and ACL permission resolution.
//!
//! Extracted from `crate::shares`: local-only owner markers, verified-owner
//! upgrades, and the fail-closed permission checks. Policy stays here (it is
//! the authority); the store and apply layers call into it.

use super::store::get_share_conn;
use super::{Share, ShareKind, ShareMode};
use crate::generated::schema::{share_grants, shares};
use color_eyre::eyre::Context;
use diesel::prelude::*;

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
pub(super) fn unverified_claim_id(claimed_owner: &str) -> String {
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
pub(super) fn upgrade_verified_owner_conn(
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
pub(super) const fn effective_public_write(kind: ShareKind, public_write: bool) -> bool {
    matches!(kind, ShareKind::Public) && public_write
}

/// Effective permission for a requester peer on a loaded share, resolved on
/// `conn`, or `None` when denied.
///
/// Fail closed everywhere: an unbound peer, unknown enum value, or any DB error
/// yields `None`. Passing the caller's connection lets a write transaction see
/// the same grant state it is about to commit alongside.
pub(super) fn permission_for_share(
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
pub(super) fn permission_for(share_id: &str, peer_id: &str) -> Option<ShareMode> {
    let conn = &mut crate::sqlite_connect().ok()?;
    let share = get_share_conn(conn, share_id).ok()??;
    permission_for_share(conn, &share, peer_id)
}

/// Whether `peer_id` may fetch this share (manifest plus blobs).
#[must_use]
pub fn can_read(share_id: &str, peer_id: &str) -> bool {
    permission_for(share_id, peer_id).is_some()
}
