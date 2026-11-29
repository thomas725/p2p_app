> **ARCHIVED** — historical record, not current behaviour.

# Share events drop JSON payloads (2026-11-29)

`SwarmEventJson.content` used to carry a `serde_json`-encoded blob for
`share_updated` and `share_rejected` (share id/revision/written/removed, or
share id/reason). No consumer ever read it: Flutter's Home only records the
Rust-rendered `notice` and reloads the share store, the TUI handles the raw
`SwarmEvent` through `event_notice`, and the web transport/tests only assert
`event_type` and `notice`. With `share_offered` now carrying a typed DTO, no
share event needs a serialized payload at all.

## What changed

- `share_event_json`'s `ShareUpdated`/`ShareRejected` arms no longer build a
  JSON string into `content`; they set only `peer_id`, `notice` and the event
  type. The match arms destructure just `peer_id` (`..`) since every other
  field existed only for the removed payload.
- The stale doc comment (which said the frontends consume a `content` payload
  "in the follow-up UI slice") was corrected to describe the notice/DTO
  contract.
- Unit tests now assert `content.is_none()` and `share_offer.is_none()` for
  both events, so an accidental reintroduction of a serialized payload fails
  the suite.

No FRB surface changed — the `SwarmEventJson` struct is identical — so no
codegen regeneration was needed.

## Verification

`cargo fmt --all -- --check`, strict `cargo ct`,
`cargo test --features test-utils,calls`, `flutter analyze` and all 305 Flutter
tests pass.
