// Pure helpers for choosing the peer a share action targets.
//
// Share actions (manifest refresh, re-advertise, publish, discovery) are only
// valid against a *connected* peer. Home owns the live connection set; Rust
// sorts it canonically. These helpers keep every picker on that same rule so a
// peer that disconnects while a route is open can never leave a stale target.

/// The connected peers offered by share network/publish/discovery pickers,
/// deduplicated and sorted by peer ID (mirrors the TUI's
/// `connected::sorted_connected_peer_ids`).
List<String> connectedShareActionPeerIds(Iterable<String> connectedPeerIds) {
  final ids = connectedPeerIds.toSet().toList()..sort();
  return ids;
}

/// The peer an action should use: the user's explicit choice while it is still
/// connected, otherwise the first connected peer. Derived on every build so a
/// disconnection/reorder can never leave a stale id; callers keep only the
/// preference, never an already-resolved target.
String? effectiveSharePeer(List<String> peerIds, String? preferred) {
  if (peerIds.isEmpty) return null;
  if (preferred != null && peerIds.contains(preferred)) return preferred;
  return peerIds.first;
}
