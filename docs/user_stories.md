# User stories (selected, tested)

Concise, user-visible stories that map to current behavior and automated tests.
This is not a full product spec; live behavior details remain in the code and
the linked docs.

## Messaging

- As a user, I can send a direct message to a peer and see my message in the DM
  transcript. (Flutter DM/group send paths; TUI DM send; `messages_test.dart`,
  TUI input/message handler tests)
- As a user, when sending fails, I see an error and my draft is kept so I can
  retry. (Flutter DM/group composer failure handling; TUI send failure popup;
  `messages_test.dart`, TUI send-failure tests)
- As a user, I can reply to a message and the quoted header stays a single
  canonical line (no injected newlines / bounded preview). (Rust `reply.rs`,
  Flutter `reply.dart`, `unit_reply.rs`, `reply_test.dart`)

## Identity & contacts

- As a user, I can set a local nickname for a peer and see it in the UI.
  (Settings/Peer Info flows; TUI local nickname editor; Flutter peer info tests)
- As a user, blocked peers remain visible but marked, and blocked traffic is
  rejected at the boundary. (Rust blocklist enforcement; Flutter/TUI markers)

## Location

- As a user, I can share a location and view a shared track as readable rows.
  (Rust-owned `location_track_point_rows`; Flutter location share/track screens;
  TUI location track rendering)

## Files/shares

- As a user, I can attach/open files and share folders with explicit ACL/scope.
  (files/share lanes, Flutter share screens, TUI shares tab)
- As a user, I can discover shares offered by a connected peer and explicitly
  add one to my local list. (Flutter share discovery screen; TUI Shares `f`/`j`/`k`/Enter;
  `share_discovery_test.dart`, `shares.rs` merge/accept tests)

## Reliability/quality

- As a developer, tests for these flows are idempotent and run in CI.
  (Rust unit/integration tests, Flutter widget tests, TUI integration tests)
- As a developer, TUI usage-simulation tests exercise key/mouse flows across
  tabs without a real network. (e.g. `tests/tui_integration.rs::test_tui_mixed_tab_session_simulation`)
