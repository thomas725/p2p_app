> **ARCHIVED** — historical record, not current behaviour.

# Location tracks keep the newest DMs under the history cap (2026-11-29)

`messages::load_location_track` read one sending device's DMs, selected canonical
`[Location]` bodies, applied the Rust-owned time filter, and sorted by the
sender's embedded timestamp. It applied `MAX_DM_HISTORY` with
`ORDER BY created_at ASC LIMIT 1000`, though: once a device had more than 1000
DMs, the query kept the *oldest* rows and silently dropped the newest location
samples. The final sort could not recover samples that had already been cut by
the `LIMIT`.

This was inconsistent with `messages::load_direct_messages`, which explicitly
selects DESC + `LIMIT` before reversing so the cap applies to the newest rows.

## What changed

- `load_location_track` now orders by `created_at DESC`, then `id DESC`, before
  applying the cap, and still sorts the selected points by their embedded
  timestamp/sequence afterwards.
- Added `load_location_track_caps_to_the_newest_dms` in
  `tests/location_integration.rs`. It fills the cap with older plain-chat DMs,
  adds two newer location rows, and proves both survive through the loader.
  The test backdates `messages.created_at` explicitly so the result does not
  depend on insert timing.

No wire type, FRB signature or web dispatch changed; both frontends call the
same Rust loader.

## Verification

`cargo fmt --all -- --check`, strict `cargo ct`,
`cargo test --features test-utils,calls`, and `python3 scripts/check_docs_links.py`
all pass.
