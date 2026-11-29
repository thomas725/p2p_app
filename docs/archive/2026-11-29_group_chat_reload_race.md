> **ARCHIVED** — historical record, not current behaviour.

# Group chat keeps live rows across an in-flight reload (2026-11-29)

`GroupChatScreen._reloadForIncoming()` reloads history from SQLite whenever a
`group_message` event arrives. It captured the visible ids before the await,
then replaced `_messages` with the fetched snapshot. If the user sent a group
message while that fetch was in flight, `_send()` appended the new row to
`_messages`, but the stale snapshot cleared it again. The message reappeared
only after the next reload.

The initial-history path already merges by id so locally appended rows survive;
the live-reload path did not. The screen now applies the same rule to both:
after the fetch, rows from the snapshot are rebuilt from Rust DTOs and any live
row whose id is not in the snapshot is appended back. Unread accounting still
uses only ids that were genuinely new relative to the pre-fetch snapshot.

The async reply and send paths now also re-check `mounted` after their awaits
before touching the controller, reply draft or widget state, closing the same
disposal window the other async handlers already guard.

## Verification

- `apps/flutter_app/test/widget/messages_test.dart` holds a reload open with a
  `Completer`, sends a message during the await, then completes the stale
  snapshot and asserts both the old history row and the sent row are visible.
- `FakeNodeApi.loadGroupMessagesOverride` accepts `FutureOr`, so a test can hold
  a history fetch open without changing production code.
- `flutter analyze` and the full `flutter test` suite pass.
