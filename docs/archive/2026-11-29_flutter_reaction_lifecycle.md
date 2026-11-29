# Flutter reaction lifecycle (2026-11-29)

Reaction chips are a live decoration keyed by the message's stable wire id, but
the shared chat body captured a row *index* when a bubble was built and the
owning screen captured that same index again after Rust answered. An incoming
message, reload or local delete between the tap and the Rust `toggleReaction`
answer could therefore move or remove the original row: the canonical chips
would land on the wrong bubble, or be dropped.

## Decisions

- `MessageChatBody.onReact` and `BroadcastChat.onReact` now carry
  `(String msgId, String emoji)` instead of `(int index, String emoji)`. The
  shared helper `toggleReaction` resolves the row by `msgId` again after Rust
  answers, so a reorder is harmless and a removed row is a no-op. Bubbles with
  no wire id supply no reaction callback (there is nothing to persist).
- The three owning screens (broadcast, DM, group) pass the id straight through;
  the direct helper/message-identity guards still run inside Rust, so Dart never
  duplicates a dedup or validation rule.
- The custom-reaction dialog is now a stateful widget that owns its
  `TextEditingController` for the route's lifetime, checks `mounted` before
  touching state after `validateEmoji`, and ignores a second Add/Enter while one
  validation is in flight. Cancel never forwards a token. This mirrors the
  Settings nickname dialog's ownership rule.

## Tests

`test/widget/messages_test.dart` covers: the id-stable update through an
in-flight reorder; a row deleted while Rust was working (no stale-index write);
a canceled custom dialog that emits no toggle; and a second submit during
validation that fires `validateEmoji` only once. The existing chip/menu/palette
and valid/invalid-token tests remain unchanged because `MessageBubble`'s public
emoji callback shape did not change.

Recorded in `docs/backlog.md`; superseded notes stay in this archive.
