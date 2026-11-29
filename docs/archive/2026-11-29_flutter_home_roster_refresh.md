> **ARCHIVED** — historical record, not current behaviour.

# Flutter refreshes Home's roster after every persisted message (2026-11-29)

Incoming broadcast/DM events only carry a nickname on some paths. Home used to
refresh its cached roster when an event had a nickname, so a first message with
no nickname left the Contacts last-seen and aggregate counts stale until another
event arrived. The TUI re-sorts and updates those rows on every message.

Several paths can also start a roster load while another is still in flight
(messages, connection events, settings writes). An older load finishing last
could overwrite a newer snapshot.

## What shipped

- Home refreshes the canonical roster after a broadcast or DM is **successfully
  persisted**, even when the envelope has no nickname. A nickname-only control
  event is still a fallback for envelopes without a persistable message.
- `_rosterLoadSequence` / `_lastRosterWrite` allow only the newest successful
  load to write peers, Contacts rows and the blocklist. A failed newer load
  leaves the last successful snapshot intact.
- The local-nickname callback reads the refreshed record from state instead of
  relying on a per-load return value.
- Three widget regressions drive the real Home event sink: a nickname-less
  broadcast, a nickname-less DM, and a gated stale load that resolves after a
  newer one. They assert both Rust calls and rendered `DataTable` cells.

## Why this shape

Rust remains the single source of roster data and ordering; Dart only decides
when to reload and which successful load may write. Refreshing after the write
means the counts and last-seen values are already in SQLite. `DataRow` keys are
not surfaced to widget finders, so the tests inspect the table widget's cells
instead of depending on a finder implementation detail.

## Verification

- `dart format` touched only `home.dart` and the new test file;
  `flutter analyze` reported no issues.
- Focused regression suite: 3/3. Full `flutter test`: 331/331.
- No FRB or web binding changed, so dispatch parity is unaffected.
