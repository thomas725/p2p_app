> **ARCHIVED** — historical record, not current behaviour.

# Flutter chat send/reply lifecycle guards (2026-11-29)

The broadcast, DM and group composers all started an asynchronous Rust save,
then unconditionally cleared the text field and reply quote when it returned.
A double tap could persist the same body twice; typing a follow-up while the
first save was in flight lost that text; and choosing a different reply (or
cancelling the quote) while a draft was being built could be overwritten by the
older, slower result. The async paths also touched widget state after a route
had been popped.

The shared `MessageInputBar` now takes a `sending` flag. DM and group screens
own an in-flight guard that disables both the send and attachment buttons for
the duration of a save while leaving the text field editable. On completion the
composer clears only when its text still matches the submitted snapshot, and a
reply quote clears only when the exact frozen `ReplyRef` used for the send is
still active. Each reply request increments a generation counter, so a later
choice (or cancel) invalidates any older draft still being built.

The DM screen additionally checks `mounted` after the picker and save awaits,
so leaving the route mid-transfer neither persists a late attachment nor
touches disposed state. Broadcast sends use the same mounted and reply-identity
guards. Group history reloads now count only `sent == false` rows as unread,
because a row saved during the fetch can already appear in the DB snapshot.

## Verification

- `FakeNodeApi` gained deterministic gates for outgoing saves and reply drafts,
  so races are driven with `Completer`s instead of timing-dependent pumps.
- `messages_test.dart` covers duplicate DM/group sends, follow-up text
  preservation, newer reply drafts winning over slow ones, disposed DM send and
  picker races, group reload unread accounting, and the broadcast reply race.
- `dart format`, `flutter analyze` and the full `flutter test` suite (319 tests)
  pass.
