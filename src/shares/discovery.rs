//! Discovery offer merge policy.

use super::{DiscoveredShare, Share, ShareKind, ShareOffer};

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
