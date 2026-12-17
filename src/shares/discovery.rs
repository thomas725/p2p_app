//! Discovery offer types and merge policy.

use super::{Share, ShareKind};
use serde::{Deserialize, Serialize};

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
