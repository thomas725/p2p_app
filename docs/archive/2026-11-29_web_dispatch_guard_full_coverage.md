> **ARCHIVED** — historical record, not current behaviour.

# Web dispatch drift guard reaches full parameterized coverage (2026-11-29)

An exhaustive FRB↔web parity audit confirmed every FRB-exposed method has a
matching web dispatch arm (the only omissions are the three documented
native-only exemptions: `initMobileDatabase`, `pollEvent`,
`attachmentFilePath`) and every web arm calls a real function.

The audit did find one test gap: the `documented_params_methods_are_routed`
drift guard covered 60 of the 73 parameterized methods directly, and the
remaining 13 were covered by dedicated tests except `dialPeer` and
`isPeerBlocked`. Both had correct live arms but no explicit
`dispatch(name, Null) → invalid params:` assertion, so a future refactor could
silently break their routing without the exhaustive guard noticing.

## What changed

- Added `dialPeer` and `isPeerBlocked` to the `documented_params_methods_are_routed`
  list in `tests/unit/unit_web_mod.rs`. Every parameterized web method now has
  the parse-before-work assertion either here or in a dedicated test.

## Verification

`cargo fmt --all -- --check`, strict `cargo ct` and
`cargo test --features test-utils,calls` all pass.
