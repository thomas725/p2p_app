> **ARCHIVED** — historical record, not current behaviour.

# Discovered-share parity (2026-11-29)

The TUI's Shares tab and Flutter's discovery route rendered the same transient
peer offers differently, and Flutter accepted offers that the canonical Rust
merge would have discarded. A malformed announcement with an empty share id
could therefore become an unusable row in Flutter that could neither be
accepted nor followed up with a manifest request.

## What changed

- `mergeDiscoveredShares` now ignores an offer whose `shareId` is empty,
  mirroring `shares::merge_discovered_share`. The existing list is returned
  unchanged rather than creating a row that cannot be acted on.
- Each discovery row now starts its subtitle with `id <shareId>`, matching the
  TUI's `id … | claimed owner …` line. The advertised owner keeps its
  "(unverified)" marker: it is still a claim from the announcing peer, not a
  verified account binding.
- Existing tests assert the share id appears in the row and that empty-id
  offers are ignored without mutating the list.

## Verification

`dart format`, `flutter analyze`, 303 Flutter tests and
`flutter build web --no-wasm-dry-run` all pass.
