> **ARCHIVED** — historical record, not current behaviour.

# Public peer-ID lookup lifecycle hardening (2026-11-29)

Phase 2 of peer discovery by ID shipped with a one-at-a-time guard at
submission, but the TUI had two ways around it:

- `Ctrl+D` on the Info tab called `begin_peer_lookup("")` unconditionally. The
  in-flight state is `InputMode::Chat` plus `pending_peer_lookup = Some(id)`, so
  `is_modal_editor()` is false and a second chord cleared the pending ID (and
  reopened an empty prompt), stranding the first query's result.
- `handle_peer_lookup_result` took `pending_peer_lookup` and set the popup for
  *every* result, including one that arrived after Esc cancelled the query or
  that belonged to a different submitted ID. A late failure could reopen the
  prompt over an unrelated popup.

Both paths are now closed in Rust, with no frontend or wire change:

- `handle_info_tab_control_chord` consumes `Ctrl+D` as a no-op while
  `pending_peer_lookup` is set, so the guard at submission cannot be bypassed.
- `handle_peer_lookup_result` ignores a result unless it belongs to the armed
  query, clears the pending state, and only then writes the popup. On failure
  it reopens the prompt prefilled with the exact submitted text.
- The matching rule lives in `peer_lookup::result_matches_query`: exact text
  equality, or equal parsed `PeerId`s when both sides parse. Rust may echo a
  pasted ID in canonical form, and unparseable failure results (e.g. "invalid
  peer ID") must still compare by text.

The optimistic "dialing {address}" notice was reviewed and left alone:
`start_peer_lookup` already rejects malformed and blocklisted targets, and
`dial_addresses_for_peer` drops addresses carrying a foreign peer suffix, so a
lookup result cannot reach the blocked/invalid branches of `dial_peer` in
practice.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils` (all suites green)

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
