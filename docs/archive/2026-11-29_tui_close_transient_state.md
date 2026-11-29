> **ARCHIVED** — historical record, not current behaviour.

# Closing a TUI chat drops its transient state (2026-11-29)

Reply drafts and explicit message cursors are intentionally keyed by
conversation so they survive ordinary tab switches. Closing a dynamic tab,
however, is a different action: Flutter drops both when a DM/group route is
popped, and TUI group-leave already cleared the group's keys. `Ctrl+W` and the
`[X]` click path both called `AppState::close_dynamic_tab`, which only cleared
Direct-tab typing state, so reopening a closed conversation could inherit a
stale quote draft or cursor.

`close_dynamic_tab` now clears both maps through the canonical
`Self::conversation_key(tab)` used by the rest of the chat verbs. Peer Info has
no conversation key and is unaffected; the fixed broadcast chat is not a
dynamic tab and keeps its draft/cursor. The regression test arms a broadcast,
DM and group draft/cursor, closes the DM and group tabs, and checks that only
the closed conversations' keys disappear.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` passed with zero failures. The stricter
`cargo ct` remains unavailable here because `alsa-sys` needs the missing system
ALSA `pkg-config` package.
