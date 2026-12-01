> **ARCHIVED** — historical record, not current behaviour.

# Flutter short ids use the Rust tail rule (2026-12-01)

The TUI shortens a stable id with `fmt::short_peer_id` — the **last** eight
characters, chosen as a distinctive end marker rather than a truncation prefix.
Flutter truncated the first eight (`dm_chat`, `group_chat`, `share_detail`) and
the first sixteen for the DM composer hint, so the same peer looked like
different ids in the two frontends.

## Change

- `util/ui_utils.dart` gains `shortIdTail(id, {max = 8})`, the single Dart
  truncation rule, documented as mirroring `fmt::short_peer_id`.
- `dm_chat.dart` (composer label + app-bar hint), `group_chat.dart` (app-bar
  hint) and `share_detail.dart` (manifest file id) call it instead of slicing a
  prefix.
- `test/unit/ui_utils_test.dart` pins the rule: fits-through, suffix-not-prefix
  on a real 31-character id, and explicit widths.
- `share_list_test.dart`'s manifest-file expectation moved from `abcdef01…` to
  `23456789…`.

`mobile_api::reply_sender_label` and `util/reply.dart`'s `messageSenderLabel`
are untouched: they are a matched 12-character pair for frozen quote sender
labels and agree with each other.

## Verification

- `flutter analyze` → no issues
- `flutter test` → 361 passed
