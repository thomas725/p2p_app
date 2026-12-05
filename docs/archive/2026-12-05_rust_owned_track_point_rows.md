> **ARCHIVED** — historical record, not current behaviour.

# Rust-owned location track point rows (2026-12-05)

Received location samples were rendered in two different places with two
different rules: Flutter's `LocationTrackScreen` formatted coordinates with
Dart's `toStringAsFixed(5)` and accuracy with `toStringAsFixed(0)`, while the
TUI only reported the exported count and the map URL. The display precision was
therefore a second source of truth next to the canonical message body, and the
TUI had no sample-level view at all.

## What changed

- `p2p_app::location::LocationTrackPointRow { coordinate, detail }` plus
  `location_track_point_rows(points)` render the canonical row text:
  `48.13700, 11.57500` and `±15 m · #2 · final`. Five decimal places is roughly
  one metre, matching the accuracy these samples carry; the sequence and final
  markers are appended in Rust.
- New FRB/web binding `locationTrackPointRows` (camelCase `coordinate`/`detail`
  on the web wire). Both Dart transports implement it — in-process FRB and the
  WS JSON path through `location_json.dart` — and `FakeNodeApi` has the test
  seam.
- Flutter's track screen loads the rows after the points and renders only those
  strings; it no longer formats latitude, longitude or accuracy itself.
- The TUI export notice now previews the newest three samples with the same
  rows (`… N older points`). It stays a notice rather than a new tab, but the
  sample text now matches Flutter exactly.
- Coverage: the Rust formatter (sequence, final marker, empty input), the web
  dispatch arm and its camelCase JSON, the TUI preview cap, and the widget test
  renders a six-decimal row string that Dart's old `toStringAsFixed(5)` could
  never produce.

`AGENTS.md` records that track display text is Rust-owned too, so a future
frontend change cannot reintroduce per-point formatting.
