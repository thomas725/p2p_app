> **ARCHIVED** — historical record, not current behaviour.

# Gate-cleanup const regression (2026-11-29)

The friend-request clippy cleanup that landed on `main` restored
`pub const fn` on `AppState::seed_broadcast_unread`. That signature had already
been removed once because the body calls `VecDeque::is_empty` and `len`, which
are not const on this toolchain. The restored `const` made the TUI binary fail
to compile under both local clippy and CI.

The fix is deliberately minimal: drop `const` again and leave the body, call
sites, and startup semantics unchanged. No frontend or wire surface changes.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils` (all suites green)
