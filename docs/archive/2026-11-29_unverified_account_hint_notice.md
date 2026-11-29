> **ARCHIVED** — historical record, not current behaviour.

# Unverified account-hint notice parity (2026-11-29)

Phase 3 friend requests sign an optional `user_id` hint with the sender's
install key. That proves the sender claimed the account ID, not that the sender
owns the account. Rust deliberately ignores the hint when persisting a contact:
`accept_contact` still requires an already verified local device→user binding
before it writes an owner-level row.

The hint was nevertheless invisible: `SwarmEvent::FriendRequestIncoming` carried
it, but the TUI dropped both that field and Rust's `notice`, rebuilding its own
text from the display label. Flutter rendered the notice verbatim, so the two
frontends could disagree.

This slice keeps the trust policy unchanged and fixes only presentation:

- `friend_request::incoming_notice` appends `— claimed account <id>
  (unverified)` when the signed request carries a hint. The wording is
  Rust-owned and explicitly says the claim is unverified.
- The TUI's `FriendRequestPrompt` now stores that exact notice; the event arm
  passes it through unchanged and the popup renders it verbatim.
- The Flutter widget test asserts the same unverified wording; no Dart
  production change was needed because `SwarmEventJson.notice` already reaches
  the dialog.

No wire type, signature bytes, DB column, FRB binding, or web method changed.
Phase 4 — verifying a signed account→device claim and using it for owner-level
contacts — remains pending.

## Verification

- `cargo fmt --all`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils`
- `flutter analyze`
- `flutter test test/widget/friend_request_test.dart`

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
