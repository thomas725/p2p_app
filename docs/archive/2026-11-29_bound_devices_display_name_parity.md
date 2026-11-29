> **ARCHIVED** — historical record, not current behaviour.

# Rust-owned bound-device display names (2026-11-29)

Flutter's Settings listed bound devices by raw peer ID, while the TUI showed
the canonical nickname/petname plus short-ID suffix. Dart cannot resolve that
name from the contact roster: the local install's own device is deliberately
not a roster row, and a foreign bound device may not be in the visible roster
either. The display name therefore has to cross the FRB/web boundary with the
device row.

## What changed

- `MobileDeviceInfo` carries a `display_name` resolved in Rust via
  `nickname::get_peer_display_name_or_short`, the same canonical lookup the TUI
  Settings pane uses. The resolution happens before the binding's `peer_id` is
  moved into the DTO; DB failures fall back to the short ID.
- Flutter Settings renders the Rust display name in each bound-device row and
  keeps the peer ID as the tap target for Peer Info. Sorting remains peer ID
  then bound-at in both frontends, so a display name never changes row order.
- FRB bindings were regenerated and the HTTP JSON converter now reads the new
  `displayName` field, so both transports expose the same DTO.
- New coverage: a Rust unit test resolves a local nickname through
  `device_info_from`, and the Settings widget test asserts that the Rust name
  renders while the tap still opens the original peer ID.

## Verification

`cargo fmt --all -- --check`, strict `cargo clippy --all-targets --features
default,mobile,test-utils,calls -- -D warnings`, and
`cargo test --features default,mobile,test-utils,calls` pass. `flutter analyze`,
all 305 Flutter tests, and `flutter build web --no-wasm-dry-run` pass. The
changed Dart files pass `dart format --set-exit-if-changed`; the wider test
directory already had formatting drift on `HEAD` and was left untouched.
