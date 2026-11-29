> **ARCHIVED** — historical record, not current behaviour.

# Flutter Peer Info follows live ping quality (2026-11-29)

The TUI's Peer Info tab reads `net_diag::peer_quality(peer_id)` on every frame,
but Flutter fetched `getPeerQuality` only once in `initState`. Opening Peer Info
before the first ping left the card at `n/a`, and a disconnect while the route
stayed open kept an obsolete RTT/loss even though Rust clears live samples as
soon as the last connection ends.

`PeerInfoScreen` now polls the existing injected `loadQuality` seam every five
seconds while mounted, matching the Settings network-card cadence. The timer is
created only when a loader is supplied, cancelled in `dispose`, and guarded by a
generation counter plus an in-flight flag: a slow earlier load cannot overwrite
a newer sample, and a late result after the route is gone is ignored. No FRB or
web surface changed; Rust still owns the canonical labels.

Two widget tests cover the behaviour: one advances the clock by five seconds,
checks the refreshed Rust labels and verifies that disposing the route stops
the poll; the other completes an in-flight load after dispose and asserts no
state update/error.

## Verification

`dart format` on the two changed Dart files, `flutter analyze` (no issues), the
focused `peer_info_test.dart` suite (19 tests) and the full `flutter test` suite
(342 tests) all passed.
