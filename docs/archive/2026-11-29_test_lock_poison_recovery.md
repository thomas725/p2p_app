> **ARCHIVED** — historical record, not current behaviour.

# Mobile test locks recover from poisoning (2026-11-29)

The canonical `shared_db_test_lock()` is process-wide. A single test that panics
while holding it poisons the mutex; every later test that calls the bare
`lock().unwrap()` then fails before reaching its own assertions, hiding the real
failure and cascading through the suite. The bin TUI tests already used
`unwrap_or_else(PoisonError::into_inner)`; the mobile library test files were the
remaining holdouts.

All ten `shared_db_test_lock().lock().unwrap()` calls in
`tests/unit/unit_mobile_api.rs` and `tests/unit/unit_mobile_node.rs` now recover
a poisoned guard the same way. The `#[serial(db)]` attribute still serialises
the tests, and each test still owns its guard until the end of the closure; this
only stops one failed test from poisoning every later one.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` passed with no failures. The stricter
`cargo ct` remains unavailable here because `alsa-sys` needs the missing system
ALSA `pkg-config` package.
