> **ARCHIVED** — historical record, not current behaviour.

# Duplicate legacy TUI test module removed (2026-11-29)

`tests/types.rs` still carried a feature-gated `mod tui_tests` with 38 tests
covering `DmTab`, `DynamicTabs`, `TabContent`, `TuiRenderState`, and the small
render helpers. All of that behavior is already covered at equal or greater
strength by the canonical suites:

- `tests/unit/unit_tui_tabs.rs`
- `tests/unit/unit_tui_render_state.rs`
- `tests/tui_state.rs`
- `tests/tui_chat.rs`
- `tests/tui_render_integration.rs`
- `tests/tui_helpers.rs`

The duplicate module also contained a display-name test that relied on an
unpinned process-global petname; the canonical equivalent pins the nickname and
is stable under parallel tests.

Before deleting the module, its two assertions with no exact canonical
counterpart were moved into the canonical render-state tests:

- `add_peer` now asserts the `last_seen` field as well as `peer_id`/`first_seen`.
- `dm_receipt_prefix` now asserts the `None` message-id arm in addition to the
  existing `Some` cases.

No production code, FRB/web surface, or wire type changed. This is a test-only
DRY cleanup; `tests/types.rs` keeps its type/fmt tests.

## Verification

- `cargo fmt --all`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils` (all suites green)

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
