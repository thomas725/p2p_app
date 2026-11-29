> **ARCHIVED** — historical record, not current behaviour.

# Last inline test modules extracted (2026-11-29)

`src/mobile_api.rs` and `src/api/mod.rs` were the remaining library files that
still inlined their test suites. Following the
[2026-11-28 extraction](2026-11-28_inline_test_extraction.md), the bodies now
live in `tests/unit/unit_mobile_api.rs` and `tests/unit/unit_api.rs` with the
standard test scaffolding header, and each source file ends with the usual
`#[cfg(test)] #[path = ...] mod tests;` declaration.

No test logic or public surface changed: `use super::*` still resolves to the
same module, and the tests were moved verbatim apart from de-indenting the
module body. The production files shrank from 866 to 449 lines and from 1,476
to 1,226 lines.

## Verification

- `cargo fmt --all -- --check`
- `cargo ct`
- `cargo test --features test-utils,calls` (all targets)
- Relative docs links resolve.
