> **ARCHIVED** — historical record, not current behaviour.

# Rust-owned friend-request consent line (2026-11-29)

`friend_request::incoming_notice` is the canonical wording for an incoming
signed invite. It already resolved the display label (requested name or sender
peer ID) for the `Friend request from …` line, but Flutter appended the consent
question in Dart from a second copy of that label. The TUI, meanwhile, added a
separate “Nothing is added to Contacts until you accept” sentence. The two
frontends could therefore ask different questions for the same invite.

This slice moves the whole prompt into Rust:

- `incoming_notice` now ends with `Add {label} to your contacts?`, using the
  same label as the first line. The unverified account hint stays display-only;
  consent and trust policy are unchanged.
- Flutter's `promptFriendRequest` renders `SwarmEventJson.notice` verbatim and
  no longer takes a Dart-side label or peer ID. Home just forwards the event
  notice over both the in-process and HTTP transports.
- The TUI popup now renders that exact notice plus its key hints; the old
  duplicated policy sentence is gone.

Rust, TUI and Flutter tests assert the canonical question. No wire type, FRB
binding, web method, DB column or signature bytes changed.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils`
- `dart format` on the two changed Dart files
- `flutter analyze`
- `flutter test`

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
