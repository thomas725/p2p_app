> **ARCHIVED** — historical record, not current behaviour.

# Share refresh loads are sequenced (2026-11-29)

Home starts `listShares()` from several places: startup, share events, route
pop callbacks, detail actions and discovery. The previous `_refreshShares`
wrote whichever result finished last, so a slow older read could replace a
newer share list in both `_shares` and the notifier watched by an open File
shares route.

The refresh now uses the same last-successful-write sequence as the roster and
group loads. Each call captures a sequence number; only the newest result that
is still newer than the last successful write may publish state. A failed newer
load leaves the last successful sequence untouched, so an older successful
load is not discarded.

A reusable per-call gate on `FakeNodeApi` makes overlapping reads deterministic
without adding a production test seam. The regression holds the startup read,
delivers a `share_updated` event that writes a newer list, then completes the
older read and asserts the open share list still shows only the newer row.

## Verification

`dart format` on the changed files, `flutter analyze` and the full
`flutter test` suite (347 tests) all passed.
