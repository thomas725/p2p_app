> **ARCHIVED** — historical record, not current behaviour.

# TUI nickname editors prefill the current value (2026-11-29)

Both Flutter nickname dialogs start with the value they are about to edit, but
the TUI opened its shared `TextArea` empty on both the Settings `n` path and the
Peer Info `n` path. Editing a name therefore meant retyping it, and pressing
Enter after opening the local editor on an otherwise unset peer could silently
create a new alias without an explicit edit.

`AppState::begin_self_nickname_edit` now seeds the editor from `own_nickname`,
and `begin_local_nickname_edit` seeds it from `local_nicknames.get(peer_id)`
only. The latter deliberately does **not** fall back to the name presented to
that peer (`self_nicknames_for_peers`) or to our own nickname: those are
different surfaces, and copying either one would make an unchanged submit
persist a local alias the operator never chose. Both editors put the cursor at
the end, matching the established `begin_bind_share` pattern so typing appends
to the existing name instead of prepending to it. Empty submissions still
cancel, and invalid input still keeps the editor open with the canonical
validation hint. A local-nickname submit equal to the prefilled alias is also a
no-op, exactly like Flutter's dialog, so pressing Enter without editing sends no
redundant write.

Two mouse/keyboard ownership tests were adjusted to clear the prefilled value
so they keep testing their original concern. New unit tests cover the prefilled
self nickname with cursor-at-end typing, the explicit local alias, an unchanged
submit, and an unset alias that inherits neither the presented nor the own
nickname and cancels without a write.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` all passed (no warnings, no failures).
