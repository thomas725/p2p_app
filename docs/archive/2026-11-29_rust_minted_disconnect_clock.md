> **ARCHIVED** — historical record, not current behaviour.

# Rust-minted disconnect clock (2026-11-29)

The last-connection row had two independent sources for "when": the Rust
`ConnectedTracker` stored an epoch value, while Flutter's `HomeScreen` called
`DateTime.now()` when the event arrived. Those clocks could disagree, and the
display label travelled separately in `SwarmEventJson.content`, so Dart still
had to assemble `timestamp · label` itself. Now the swarm handler mints the
clock exactly once and the whole row crosses the boundary as one canonical DTO.

## What changed

- `SwarmEvent::PeerDisconnected` is a struct variant carrying `peer_id` and
  `at: f64`. `swarm_handler::handle_connection_closed` stamps `at` with
  `current_timestamp()` at close time. Both frontends feed that same value into
  their `ConnectedTracker` instead of re-reading the clock at handling time.
- `SwarmEventJson` gains `last_connection: Option<LastConnection>`.
  `disconnected_event_json` builds it from the event's `at` via
  `LastConnection::from_epoch`, resolving the label through the canonical
  nickname/petname lookup; `content` is no longer used for this event. Every
  other event constructor inherits `None` from `default_event` (the explicit
  `message_event_json` literal was updated too).
- Flutter's `LiveStatus` collapses from four fields (`lastConnectionAt`,
  `lastConnectionPeerId`, `lastConnectionLabel`, `lastConnection`) to a single
  `LastConnection?`. `HomeScreen` stores the event DTO verbatim; the restart
  fallback loads the same shape from Rust; Settings renders
  `timestamp · label` without formatting a clock or resolving a petname. The
  now-unused `formatTimestamp` helper was removed from `ui_utils.dart`.
- The web transport decodes `lastConnection` through the shared
  `lastConnectionFromJson`, so browser and in-process clients see the DTO.

## Verification

`cargo fmt --all -- --check`, strict `cargo ct`, and
`cargo test --features test-utils,calls` pass (the opt-in `tui-audio` feature
was excluded locally because this box lacks the ALSA system library; it is not
part of the default build). `dart format`, `flutter analyze`, all Flutter
widget tests, and `flutter build web --no-wasm-dry-run` pass. New coverage
asserts the Rust DTO and event timestamp on both paths plus exact DTO rendering
in the Settings and Home widget tests.
