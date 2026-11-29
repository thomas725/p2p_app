> **ARCHIVED** — historical record, not current behaviour.

# Rust-owned share-event notices (2026-11-29)

The TUI's Shares tab keeps a "Last event" line for incoming share offers,
manifest updates and rejections. Flutter refreshed its share list on the same
events but showed nothing, so a peer offer or a rejected write was invisible
unless the user happened to be watching the list change. The wording also lived
in a private helper inside the TUI binary (`share_event_notice`), which meant
the two frontends could not converge on one text.

## What changed

- `shares::event_notice(&SwarmEvent) -> String` is the canonical formatter. It
  stays pure and total: share variants get the existing wording verbatim, any
  other event gets an explicit fallback rather than a panic. The TUI binary
  deleted its private copy and calls the library helper.
- `SwarmEventJson` gained `notice: Option<String>`. `share_event_json` fills it
  from the canonical formatter for every share variant; other events leave it
  `None`. `content` keeps the structured JSON payload the discovery route and
  detail loaders already parse, so nothing about the wire payload changed.
- The web transport's `eventFromJson` reads `notice`, and Home stores it in a
  notifier alongside the live share rows. `ShareListScreen` listens to both
  with one `ListenableBuilder`, and `ShareList` renders the line verbatim under
  the header as `Last event: …` with a stable `shares-last-event` key.
- FRB bindings were regenerated with 2.13.0 and the generated Rust allow header
  was restored per the regeneration protocol.

## Verification

`cargo fmt --all -- --check`, clippy with the validated feature set
(`default,mobile,test-utils,calls`, `-D warnings`), the Rust suites, `dart
format`, `flutter analyze`, 302 Flutter tests and `flutter build
web --no-wasm-dry-run` all pass. Rust tests assert the exact notice text on the
event envelope (and no notice on unrelated events); Flutter tests cover the
JSON parse and the rendered line.

## Incidental fix

`AppState::seed_broadcast_unread` had been marked `const` in a prior commit but
calls non-const `VecDeque` methods. That broke every Rust target on the pinned
toolchain; the `const` qualifier was removed so the gates can run.
