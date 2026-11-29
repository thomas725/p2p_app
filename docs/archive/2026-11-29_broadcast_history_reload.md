> **ARCHIVED** — historical record, not current behaviour.

# Broadcast history reloads preserve live rows (2026-11-29)

Home cleared and repopulated `_messages` from `loadBroadcastMessages` with no
guard. A live broadcast appended while the DB snapshot was in flight could be
wiped, and an older load finishing after a newer one could overwrite the newer
snapshot. DM and group chats already used a generation counter plus an id-based
merge for exactly this race.

`HomeScreen._loadHistory` now increments `_historyGeneration`, ignores a result
when it is stale or the screen was disposed, and merges rows the snapshot does
not know about instead of clearing every live message. The snapshot stays
authoritative for ids it contains; live-only rows are appended in arrival
order. The service restart path still loads before restarting polling, and the
generation/merge pair removes the remaining window where an earlier load can
land late.

A widget regression gates the loader, delivers a real broadcast event so its
row is appended, then resolves the older snapshot and asserts both rows remain.
A reusable gate on `FakeNodeApi` makes that timing deterministic without adding
a production test seam.

## Verification

`dart format` on the changed files, `flutter analyze` and the full
`flutter test` suite (346 tests) all passed.
