//! Share offer materialisation.

use super::owners::{is_unknown_owner_id, unknown_owner_id, unverified_claim_id};
use super::store::create_share_with_id;
use super::{MAX_OWNER_CLAIM_LEN, Share, ShareOffer, get_share, offer_for, validate_share_name};
use crate::generated::schema::shares;
use color_eyre::eyre::{Context as _, eyre};
use diesel::{ExpressionMethods as _, QueryDsl as _, RunQueryDsl as _};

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
