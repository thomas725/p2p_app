> **ARCHIVED** — historical record, not current behaviour.

# TUI refreshes Groups rows when an invite is accepted (2026-11-29)

Accepting a group invite in the TUI materialized the group row, recorded local
membership and subscribed the swarm to the group topic. It did not refresh
`AppState::group_summaries`, which is the cached list the Groups tab renders and
clicks. The joined group therefore stayed invisible until a group message
arrived or the user refreshed, unlike Flutter where the accept path always
calls `_refreshGroups()` in `finally`.

## What shipped

- `handle_group_invite` reloads `group_summaries()` after materializing the row
  and membership, before queuing `SubscribeGroup`.
- Both command-processor invite tests assert the cached Groups row (id, display
  name and member count), not just the database and queued command. The
  existing-name case also verifies that re-accepting an invite keeps the
  canonical group name.

## Why this shape

The reload belongs in the invite handler: that is where the database changes,
and it matches the incoming group-message path, which already refreshes the
same cache. All later interactions (rendering, selection, group chat open)
continue to read the canonical cached list; no per-frame database query or
extra event surface was added.

## Verification

- `cargo test --features default,mobile,test-utils,calls --bin p2p_chat_tui
  test_handle_group_invite` passes both invite regressions.
- `cargo clippy --all-targets --features default,mobile,test-utils,calls --
  -D warnings`, the full Rust suite for the same features and
  `cargo fmt --all --check` pass. `cargo ct`/`cargo t` with `--all-features`
  cannot build here because the optional `tui-audio` feature needs the ALSA
  development package, which is absent from this environment.
- No FRB/web binding changed, so dispatch parity is unaffected.
