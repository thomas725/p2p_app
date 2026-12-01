> **ARCHIVED** — historical record, not current behaviour.

# Sender labels use the short-id tail rule (2026-12-01)

The short-id rule in this codebase is a **tail**: Rust's `fmt::short_peer_id`
returns the last eight characters (like a Git short hash), and the TUI prints
that form through `fmt::peer_display_name` for any sender without a nickname.
Flutter still sliced the first twelve characters in the bubble header, the
copy-to-clipboard transcript and the frozen reply sender, so the same unnamed
peer read as `12D3KooWJ5hZ` in Flutter and `2cVf6yHk` in the TUI.

## Change

- `mobile_api::reply_sender_label` freezes `crate::fmt::short_peer_id` instead
  of `peer_id.chars().take(12)`. The nickname-first / `Me` fallback order is
  unchanged.
- `util/reply.dart`'s `messageSenderLabel` calls `shortIdTail(peerId)` (the
  existing helper that mirrors `fmt::short_peer_id`) instead of
  `peerId.substring(0, 12)`. Nickname / `Me` / `Unknown` rules are unchanged.
- `test/unit/reply_test.dart` pins the Dart rule (nickname, own row, suffix-not-
  prefix, short id kept, unknown). `unit_mobile_api.rs`'s peer-draft expectation
  moved from the prefix to the tail.

Already-frozen replies keep their stored `sender` string: a `ReplyRef` is an
immutable snapshot by design, so only new quotes use the tail.

## Verification

- `cargo clippy -p p2p_app --lib --bins --tests --features test-utils`
- `cargo test --features test-utils -p p2p_app --lib reply_draft`
- `flutter analyze` → no issues
- `flutter test test/unit/reply_test.dart test/unit/ui_utils_test.dart`
- `flutter test test/widget/messages_test.dart`
