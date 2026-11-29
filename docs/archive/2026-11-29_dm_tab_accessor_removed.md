> **ARCHIVED** — historical record, not current behaviour.

# Test-only DM tab accessor removed (2026-11-29)

`DynamicTabs` exposes `dm_tabs` as a public field, and production code reads it
directly. `get_dm_tab(&self, &str)` was a read-only convenience wrapper whose
only callers were tests:

- `tests/unit/unit_tui_tabs.rs`
- `tests/tui_chat.rs`
- the legacy feature-gated module in `tests/types.rs`

The wrapper is gone. Its assertions now inspect `dm_tabs` with `iter().any(...)`,
so the peer-scoped lookup behavior stays covered without maintaining a second
access path. The redundant "nonexistent lookup returns `None`" test was deleted:
the canonical empty-`DynamicTabs` test already asserts both DM and group tab
counts are zero.

No production behavior, FRB/web surface, or wire type changed.

## Verification

- `cargo fmt --all`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils` (all suites green)

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
