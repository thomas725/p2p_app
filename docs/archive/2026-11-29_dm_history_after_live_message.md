> **ARCHIVED** — historical record, not current behaviour.

# DM history survives a live message before the tab opens (2026-11-29)

`load_dm_messages` used the existence of `dm_messages[peer_id]` as its "history
already loaded" marker. That queue is also created by `apply_dm_to_state` when a
DM arrives while no tab is open, so the first live message made the loader think
history was loaded. Opening the conversation showed only messages received in
this session; everything persisted from earlier sessions was hidden until
restart.

`AppState` now tracks `dm_history_loaded` separately. A live DM fills the
display/id queues but does not set the marker, so opening the tab still loads
SQLite. The loader takes the live queues only after the DB query succeeds and
merges them into the snapshot by wire msg id: DB rows are authoritative (stable
timestamps, edit/encryption markers, reply headers, DB row ids), a live row with
a matching id is dropped, an unmatched live row is appended newest, and
nickname-only control rows (no wire id) are ignored. A failed query leaves the
marker unset so the next open retries without losing the live rows.

## Verification

- `test_merge_dm_history_keeps_db_rows_and_appends_only_new_live_rows` checks
  ordering, wire-id dedup, control-row filtering and aligned id queues.
- `test_load_dm_messages_merges_persisted_history_with_live_rows` persists a DM,
  seeds a live transcript without the marker, and asserts both rows appear once
  after loading and stay stable on a second open.
- `app_state_with_dm_messages` now marks its seeded transcript as loaded so
  existing tests keep exercising the alignment path.
