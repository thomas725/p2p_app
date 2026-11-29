> **ARCHIVED** — historical record, not current behaviour.

# Guarded broadcast sends (2026-11-29)

`BroadcastChat` used to call `onSend(text)` without awaiting it and cleared its
composer immediately. Home's broadcast save and file-picker send had no
in-flight guard either. A failed save therefore lost the draft, and two
attachment picks could overlap. DM and group chats already had a single-flight
save guard and cleared only a still-unchanged draft after success.

Broadcast sends now follow that same contract with one flag shared by the text
composer and the file picker, because Home owns the broadcast message state
while `BroadcastChat` lives in the `IndexedStack`:

- `HomeScreen` sets `_broadcastSending` before the first `await` in both send
  paths and clears it in `finally`, so a double tap or a second attachment pick
  cannot start another save.
- `_sendBroadcast` returns whether the save succeeded; `BroadcastChat` awaits it
  and clears the controller only when the field still holds the exact submitted
  text. Text typed during the round trip survives; a failed save keeps the
  draft.
- Both send affordances are disabled while the save is pending, but the text
  field stays editable, matching DM/group behaviour.

Three widget regressions cover a failed send, a double tap, and a follow-up
typed during an in-flight save.

## Verification

`dart format` on the changed files, `flutter analyze` and the full
`flutter test` suite (345 tests) all passed.
