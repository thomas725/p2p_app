> **ARCHIVED** — historical record, not current behaviour.

# Open DM routes follow live Home peer rows (2026-11-29)

`DmChatScreen` used to render the `MobilePeerRecord` handed to its constructor. A
roster refresh while the chat stayed open — for example after a nickname change,
a device binding or a fresh last-seen timestamp — updated Home but left the DM
app-bar title, the `Broadcast from …` pane header and the location-track label
showing the old device name until the route was reopened. The TUI reads live
`AppState` every frame, so this was a Flutter-only staleness gap.

`DmChatScreen` now takes optional `peerRows` / `contactRows` notifiers. It
resolves the conversation partner by stable peer id on every rebuild and pushes
the same notifiers into a locally opened Peer Info, so a host-supplied callback
and the standalone fallback both see live rows. The constructor snapshot remains
the fallback for standalone embeds, and message senders absent from the roster
are synthesized from their peer id just like Home's broadcast-sender fallback.
Home and `PeerInfoScreen` forward their notifiers on both DM push paths.

No FRB or web binding changed. The message widget suite now starts each test
from a fresh fake `nodeApi` instead of inheriting a previous test's transport,
and covers the live app-bar/context header and the fallback Peer Info sender.

## Verification

- `dart format` touched only the changed Dart files.
- `flutter analyze` reported no issues.
- Focused `messages_test.dart` and full `flutter test` passed (340 tests).
