> **ARCHIVED** — historical record, not current behaviour.

# Typed share-offer event DTO (2026-11-29)

A `share_offered` event used to smuggle a Rust-built, camelCase `ShareOffer`
JSON string through `SwarmEventJson.content`, which Dart decoded and merged with
a hand-mirrored copy of Rust's discovery policy. That duplicated the wire shape
in two languages and left one bad announcement able to break the event stream.
Now Rust puts the advertisement on the event as a typed DTO; no frontend parses
Rust-built JSON.

## What changed

- `SwarmEventJson` gains `share_offer: Option<crate::shares::ShareOffer>`.
  `share_event_json`'s `ShareOffered` arm fills it directly and leaves `content`
  untouched; every other event inherits `None` from `default_event` (the
  explicit `message_event_json` literal was updated too).
- FRB hands native Flutter the typed `ShareOffer` object. Web still needs
  camelCase keys, so the field serializes through the canonical
  `ShareOfferJson` view via a small `SerializeShareOffer` trait bridge — the
  domain type keeps snake_case for the p2p share lane and DB.
- Flutter's `HomeScreen._recordDiscoveredOffer` reads `event.shareOffer` and no
  longer decodes `content`. `HttpNodeApi.eventFromJson` decodes the web field
  through the shared `shareOfferFromJson`. The now-dead
  `discoveredShareFromEvent` helper (and its `dart:convert` import) was removed
  from `share_discovery.dart`; the merge policy stays in Dart only because the
  discovery notifier is Dart state.
- FRB bindings were regenerated (2.13.0) with the strict clippy allow-list
  restored.

## Verification

`cargo fmt --all -- --check`, strict `cargo ct`, and
`cargo test --features test-utils,calls` pass. `dart format`, `flutter analyze`
and all 305 Flutter tests pass, including new coverage that asserts the typed
offer on both the native DTO shape and the camelCase web JSON. `flutter build
web --no-wasm-dry-run` succeeds.
