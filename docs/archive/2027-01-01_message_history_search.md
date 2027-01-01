# Message-history search (2027-01-01)

> **ARCHIVED** — a completed feature slice, kept for context. It is not
> maintained and may describe behaviour that no longer exists. Current
> documentation: [docs/README.md](../README.md).

## What shipped

Conversation-scoped search over stored chat history, in the Rust core and all
three frontends (TUI, Flutter native, Flutter web):

- **Core** — `messages::search_chat_rows` (broadcast/DM scope enum) and
  `groups::search_group_messages`: SQLite `LIKE` (ASCII case-insensitive) with
  the needle's `%`/`_`/`\` escaped by `fmt::like_pattern`, tombstones excluded,
  the cap applied to the *newest* matches, oldest-first result — the same
  contract as the history loaders.
- **DTO** — `mobile_node::ChatSearchResult`: every display string (canonical
  sender label, snippet with attachment chip + edited marker + `[e2e]` prefix,
  timestamp) is produced by Rust; frontends only lay rows out.
- **Surfaces** — FRB `api::search_chat_messages`, web `searchChatMessages`
  (routed in the documented-params drift guard), TUI and Flutter UIs.
- **TUI** — `Ctrl+F` on Chat/DM/Group opens a modal query box
  (`InputMode::SearchingMessages`); results render as a centered overlay
  (`render_message_search_overlay`) with a `j`/`k`/arrow cursor; Enter jumps by
  re-using the per-conversation `MessageSelection` anchor (wire id → DB id) and
  reveals the row exactly like `Ctrl+Up`/`Ctrl+Down`. Esc closes one layer
  (results first, then the query box); any other key dismisses the overlay and
  falls through to the composer.
- **Flutter** — a search action on the broadcast header, DM app bar and group
  app bar opens the shared owned-text prompt, then lists hits; tapping a hit
  scrolls to the row via `MessageChatBody.jumpToMessage` (per-row GlobalKeys,
  pruned to the loaded rows; a duplicated row id only ever keys the first
  occurrence so one key can never mount twice).

## Why the scope enum / flat-arg split

Broadcast and DM rows share the `messages` table, so one query must never mix
them: `ChatSearchScope` makes that unrepresentable, and the mobile facade picks
the scope from flat FRB/web args (`groupId` wins, then `peerId`, both null =
broadcast) so no new wire type is needed.

## Tests

`unit_messages.rs` / `unit_groups.rs` (scope isolation, case-insensitivity,
literal wildcards, blank-query refusal, tombstone skip, newest-cap ordering),
`unit_mobile_node.rs` (facade scope-pick + DTO mapping), `unit_web_mod.rs`
(routing drift guard), `unit_bin_tui_message_search.rs` (formatting, anchors,
state machine, DB submit), `unit_bin_tui_search_actions.rs` (chord + overlay
key map), `tui_render_integration.rs` (overlay render incl. the no-matches
state), `chat_search_test.dart` (hit list + jump, empty state, blank-cancel,
failure SnackBar).

Backlink: the item was tracked in `docs/backlog.md` (2027-01-01 gap analysis,
"Message-history search").
