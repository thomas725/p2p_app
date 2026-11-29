> **ARCHIVED** — historical record, not current behaviour.

# Flutter share routes follow live Home state (2026-11-29)

The share list already received Home's canonical row and Rust-built event
notices, but opening a detail/discovery route froze everything else: the
connected-peer list and the share row were captured when the route was pushed.
A peer disconnecting while the route stayed open left a picker offering a dead
id, and a manifest arriving from a peer left the open detail route showing an
old revision until the user manually refreshed.

## What shipped

- `connectedShareActionPeerIds` and `effectiveSharePeer` moved out of
  `share_list.dart` into `src/util/share_peers.dart`. The first is the canonical
  deduplicated, ID-sorted connected set (the same rule as the TUI's
  `connected::sorted_connected_peer_ids`); the second resolves a user preference
  only while it is still connected, falling back to the first connected peer.
- Home owns a `_sharePeerIds` notifier, refreshed in `_syncLiveStatus()` only
  when the sorted set actually changes (`listEquals`), disposed with the other
  notifiers, and piped into the discovery/detail route builders via
  `ValueListenableBuilder`. Open pickers now follow connects/disconnects live.
- Network, publish and discovery pickers store only `_preferredPeerId` and call
  `effectiveSharePeer(widget.peerIds, ...)` at build and at action time. An
  explicit choice survives a reorder or a temporary disconnect; a stale choice
  can never be sent on the wire. Publish still clears its deletion draft when
  the cached manifest changes.
- `ShareDetailScreen` takes optional `shareRows` / `notice` notifiers from Home.
  It follows the canonical row by share id, re-reads manifest/grants without a
  loading flash when that row changes, and renders the Rust-built notice verbatim
  as `Last event` (the same string the list and the TUI show). Listeners are
  attached/detached on widget identity changes and removed on dispose.

## Why this shape

All three pickers use one pure helper, so Dart cannot reinvent peer ordering or
staleness rules; Rust remains the authority for the connected set and for the
notice text. Keeping the widget APIs additive (the notifiers are optional)
means existing widget tests and alternate embeds keep working unchanged. The
detail route listens to the row rather than re-reading the database itself: the
store is already canonical, and the notifier carries its updates to every open
view of the same share.

## Coverage

- `share_list_test.dart`: helper ordering/fallback cases, detail follows a live
  revision and `Last event` notice, and reloads manifest/grants on row change.
- `share_network_test.dart`: explicit preference survives a reorder and a
  disconnect, and is restored when the peer reconnects.
- `home_share_delete_test.dart`: a real Home → share detail route sees a
  `peer_connected` / `peer_disconnected` change in its open picker.
- `dart format`, `flutter analyze`, focused share tests and the full Flutter
  suite (327 tests) pass. No FRB/web binding changed, so dispatch parity is
  unaffected.
