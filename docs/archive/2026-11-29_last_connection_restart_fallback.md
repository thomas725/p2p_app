> **ARCHIVED** — historical record, not current behaviour.

# Last-connection fallback after a restart (2026-11-29)

Flutter's Settings showed "Last connection lost: Never" immediately after a
restart, while the TUI reported the newest known peer from the database. The
in-session `peer_disconnected` event already carried Rust's canonical label, but
a fresh process has no such event, so Flutter had no source for the row.

## What changed

- `connected::LastConnection` is the shared DTO: peer id, canonical display
  label and a local `YYYY-MM-DD HH:MM:SS` timestamp. Rust resolves both the
  label (via the canonical nickname/petname lookup) and the clock, so no
  frontend recomputes either.
- `fmt::format_epoch_seconds` is the single formatter for the live
  `ConnectedTracker` clock. The TUI's `format_lost_at` helper and Flutter's
  fallback now both go through it; the old TUI-local chrono conversion is gone.
- `mobile_api::get_last_connection` is the resolver: this session's last
  disconnect wins, otherwise the known peer with the newest `last_seen`. DB
  errors degrade to `None`. The internal `mobile_node::last_disconnection`
  accessor is FRB-ignored; only the resolver crosses the boundary.
- `api::get_last_connection` (FRB) and the matching `getLastConnection` web
  method carry the same struct over both transports. The web no-param drift
  list covers the new method.
- Flutter's `HomeScreen` loads the fallback best-effort when Settings opens and
  no disconnect has been seen this session. `LiveStatus` carries it, and
  Settings prefers the live event, then the Rust fallback, then "Never". A live
  disconnect always wins; starting or stopping the node clears both sources.

## Verification

`cargo fmt --all -- --check`, strict `cargo clippy --all-targets --features
default,mobile,test-utils,calls -- -D warnings`, and
`cargo test --features default,mobile,test-utils,calls` pass. `dart format`,
`flutter analyze`, all 305 Flutter tests, and
`flutter build web --no-wasm-dry-run` pass. New coverage: `LastConnection`
construction/serialization and the web no-param drift guard on the Rust side;
Settings and Home widget tests for the restart fallback on the Dart side.
