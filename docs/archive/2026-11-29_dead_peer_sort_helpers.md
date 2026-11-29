> **ARCHIVED** — historical record, not current behaviour.

# Dead peer-sort helpers removed (2026-11-29)

The Contacts table moved to a canonical sort path a while ago:
`AppState::resort_peers()` refreshes stats, rebuilds the contact rows from the
whole live peer deque, and delegates ordering to
`contacts::sort_canonical_rows` (shared with Flutter and web through
`mobile_api::sort_contacts` / `sort::sort_rows_by_column`). Rendering and
header-click geometry use `contact_table_rows_range` +
`peer_table_visible_range` over the same flattened contact plan.

That left a cluster in `src/tui_helpers.rs` with no production callers:

- `sort_peers_table` / `sort_peers_by_column` — an older five-column sort with
  its own peer-id tie-break and in-place deque rebuild.
- `peer_table_row` / `peer_table_rows_range` — a windowed row builder fed by
  that sort (its lookup trait `PeerMessageMap`, implemented for both `HashMap`
  and `BTreeMap` DM maps, existed only to serve these two).

## What changed

- Removed all five helpers and the `PeerMessageMap` trait/impls from
  `src/tui_helpers.rs`; trimmed its now-unused `HashMap`/`StringMap` imports.
- `AppState::rebuild_contacts` now reads the DM count directly from its
  `BTreeMap` (`self.dm_messages.get(...).map_or(0, VecDeque::len)`) instead of
  going through the removed trait.
- Deleted the six tests that only exercised the removed helpers. Their sort
  semantics (case-insensitive name, count columns, canonical seen parsing with
  zero on failure, stable-id tie-break, whole-ordering reversal on descending)
  remain covered by `tests/unit/unit_sort.rs` and `unit_contacts.rs`; header
  labels/widths/visible-range and the flattened contact windowing stay in
  `unit_tui_helpers.rs`.
- Ported the one piece of coverage that *was* unique — "never drop peers when
  the `VecDeque` ring buffer wraps" — onto the real path as
  `test_resort_peers_keeps_all_peers_when_deque_wraps` in
  `tests/unit/unit_bin_tui_state.rs`. It fills the ring, pops the front and
  pushes a new back peer (so `as_slices().1` is non-empty), calls
  `resort_peers()` and asserts all eight surviving peers appear in `contacts`.
- Updated `test_peer_header_click_maps_each_column` to build its widths from
  `contact_table_rows_range` over `state.contacts` — the same geometry the
  production click handler uses — instead of the removed peer-row builder.
- Refreshed the two live `AGENTS.md` lines that named the deleted functions.

No behaviour changed: this is a dead-code and test-consolidation slice.

## Verification

`cargo fmt --all -- --check`, clippy with the full test feature set (exit 0, no
warnings) and all 27 Rust test suites pass. The canonical wrapped-deque
regression passes in isolation and in the full run.
