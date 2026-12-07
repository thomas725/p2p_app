import 'package:p2p_app_flutter/src/rust/shares.dart' show ShareOffer;

/// One advertised share together with the connection peer that sent it. Peer
/// identity matters: the same share id from two peers is two separate offers,
/// and only the connection peer can serve its manifest.
typedef DiscoveredShare = ({String peerId, ShareOffer offer});

/// Merge an advertised offer into the discovered list without duplicating
/// retransmits. The newest announcement for the same peer/share replaces the
/// old row so a peer's current name/revision is what the user sees.
List<DiscoveredShare> mergeDiscoveredShares(
  List<DiscoveredShare> existing,
  String peerId,
  ShareOffer offer,
) {
  // Mirrors Rust's shares::merge_discovered_share: an offer without an id
  // cannot be accepted or used for a manifest follow-up, so it never becomes
  // a row. Home may parse a malformed announcement; it must not reach the UI.
  if (offer.shareId.isEmpty) return existing;
  final index = existing.indexWhere(
    (row) => row.peerId == peerId && row.offer.shareId == offer.shareId,
  );
  if (index < 0) {
    return [...existing, (peerId: peerId, offer: offer)];
  }
  return [
    for (var i = 0; i < existing.length; i++)
      if (i == index) (peerId: peerId, offer: offer) else existing[i],
  ];
}
