> **ARCHIVED** — historical record, not current behaviour.

# Direct-tab scroll and close state are owned by `AppState` (2026-11-29)

Direct tabs keep two independent scroll panes (top: that peer's broadcasts,
bottom: the DM transcript). The renderer projected both maps into
`TuiRenderState` and inserted defaults **only in that clone**, so input could
arrive before the first frame — or after a tab was opened by a path that did not
seed both maps — and the keyboard/wheel handlers' `get_mut` silently dropped the
event. Reopening an existing tab used `dynamic_tabs.add_dm_tab` directly, which
had the same gap.

Closing had a parallel split: `Ctrl+W` forgot the peer's transient typing state,
but the tab bar's `[X]` removed the tab directly. A reopened conversation could
therefore show a stale "typing…" title.

`AppState` now owns one `open_dm_tab` / `ensure_dm_scroll_state` pair that seeds
both maps before adding (or focusing) the tab, and one `close_dynamic_tab` that
clears typing state, removes the tab and focuses a valid neighbour. Every
production DM-open path (Contacts keyboard/mouse, Peer Info, incoming live DM)
uses the open helper; both close paths use the close helper. Keyboard and wheel
scroll handlers also self-heal a missing entry instead of returning early, so a
state restored from an older session remains usable.

## Verification

- `test_open_dm_tab_initializes_both_scroll_panes` guards both maps and preserves
  an existing scroll position on reopen.
- Keyboard and mouse regressions remove a pane's entry and assert the next
  Down/End event recreates it and scrolls/unread-clears correctly.
- `test_apply_dm_to_state_adds_message_and_tab` asserts a live DM auto-opens a
  tab with both panes ready for input.
- `test_tab_click_close_button_clears_dm_typing` drives the real mouse close
  path and asserts both typing maps are empty.
