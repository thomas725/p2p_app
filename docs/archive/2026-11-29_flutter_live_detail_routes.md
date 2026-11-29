> **ARCHIVED** — historical record, not current behaviour.

# Open Flutter detail routes follow live Home data (2026-11-29)

`PeerInfoScreen` and `GroupChatScreen` used to render the rows handed to their
constructors. A roster or group refresh that landed after the route opened — for
example from an incoming message or an accepted invite — updated Home but left
the detail page showing an old nickname, seen time, contact stats, group name or
member count until the user reopened it.

Home's Rust-sourced snapshots are now the live source for those routes:

- `_peerRows`, `_contactRows` and `_groupRows` are `ValueNotifier`s, disposed with
  the shell. The ordinary private list getters/setters remain, so the rest of
  `HomeScreen` is unchanged.
- Peer Info and Group Chat take optional notifiers and use `ListenableBuilder`
  to resolve their stable peer id / group id on every rebuild. The constructor
  snapshot stays the fallback for standalone embeds and synthesized message
  senders that never appear in the live roster. A nickname set during the visit
  is layered over the refreshed row.
- Group list writes are sequenced with `_groupLoadSequence` / `_lastGroupWrite`
  and routed through `_applyGroups`. Accepted invites and the stop path advance
  that sequence themselves, so a slow `listGroups()` from before the write
  cannot evict the newer state; the invite path copies the list before adding.

## Verification

- Widget regressions cover live roster rows updating an open Peer Info page,
  an open Group Chat following Home's live group row, and a stale group load
  completing after a newer invite.
- `dart format` touched only the seven changed Dart files; `flutter analyze`
  reported no issues and full `flutter test` passed 338/338.
- No FRB or web binding changed, so dispatch parity is unaffected.
