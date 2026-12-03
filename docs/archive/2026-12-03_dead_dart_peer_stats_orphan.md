> **ARCHIVED** — historical record, not current behaviour.

# Removed the orphan Dart `PeerMessageStats` mirror (2026-12-03)

`apps/flutter_app/lib/src/rust/messages.dart` was a hand-maintained copy of the
Rust-internal `messages::PeerMessageStats` struct. It survived because FRB does
not reach that struct (`rust_input` covers `crate::api`, `crate::mobile_api`,
`crate::mobile_node`), so `flutter_rust_bridge_codegen` never generated or
refreshed it. An `api_test.dart` group read the file and asserted its field set
so the mirror could not silently drift.

That guard kept a dead class alive: nothing in the Flutter app imported it. The
live peer-stats surface is the generated `mobile_api::PeerWithStats` (one
`getPeersWithStats()` round trip), which already carries the DM and
broadcasts-sent-to-peer counts both the Contacts table and the TUI render.

## What changed

- Deleted `apps/flutter_app/lib/src/rust/messages.dart`.
- Dropped the file-reading drift-guard group from
  `apps/flutter_app/test/unit/api_test.dart`; the remaining `deleteMessage`
  surface check stays.
- Updated the `AGENTS.md` rules/relevant-files entries so the next agent does
  not look for the orphan or a per-peer `messages::get_peer_stats` query (only
  the bulk `get_all_peer_stats` exists).

Rust still owns the aggregation; `messages::PeerMessageStats` remains the
internal bulk-query row and `PeerWithStats` is its FRB projection.
