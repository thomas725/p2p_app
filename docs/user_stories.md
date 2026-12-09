# User stories (current)

Concise, user-visible stories for the supported surfaces (TUI + Flutter). This
is not a full spec; behavior details live in code and linked docs.
Historical/closed stories with acceptance criteria live in
[`archive/2026-04-17_user_stories.md`](archive/2026-04-17_user_stories.md).
Open engineering/product work lives in [`backlog.md`](backlog.md).

## Messaging
- **Broadcast chat:** As a user, I can send a message to connected peers and see
  broadcast history, sender labels, replies, edits, reactions, delivery ticks,
  and attachments. (Flutter broadcast/chat widget tests incl. session simulation;
  TUI transcript/render tests)
- **Copy transcript:** As a user, copied chat selections include sender, quoted
  reply (when present), message body, edited marker, and timestamp.
  (Flutter copy-selection tests; TUI transcript rendering)
- **Direct messages (DM):** As a user, I can open a DM with a contact/device,
  send/receive direct messages, see history, reply/quote, edit/delete my own
  local copies, react, and see delivery/typing state. (`messages_test.dart`,
  `dm_chat_session_test.dart`, TUI DM/message handler tests)
- **Send failure feedback:** As a user, when sending fails I see an error and my
  draft is kept so I can retry. (Flutter DM/group/broadcast text+attachment
  send-failure and reply-draft-preserved widget/HomeScreen tests; TUI
  queue-failure restores composer+reply draft, places cursor at end, and removes
  the unsent row; TUI save-failure popup tests)
- **Group chat:** As a user, I can create/join a group, receive invites, send
  and receive group messages, and keep group history in sync.
  (`group_chat_session_test.dart`, TUI/group tests)

## Identity & contacts
- **Contacts/Peer Info:** As a user, I can see discovered contacts/devices, open
  Peer Info, inspect name origin/stats, and manage local nicknames.
  (Flutter peer info tests; TUI peer-info/settings tests)
- **Blocked peers:** As a user, blocked peers remain visible but marked, and
  blocked traffic is rejected at the boundary. (Rust blocklist enforcement;
  Flutter/TUI markers)

## Files/shares/location
- **Attachments:** As a user, I can attach/open files and share attachments in
  chats. (files/share lanes, Flutter attachment tests)
- **File shares:** As a user, I can create/bind/snapshot/publish/accept shares
  and manage manifests/grants from supported frontends. (Flutter share screens;
  TUI shares tab/tests)
- **Share discovery:** As a user, I can discover shares offered by a connected
  peer and explicitly add one. (Flutter share discovery; TUI Shares
  `f`/`j`/`k`/Enter; `share_discovery_test.dart`, shares tests)
- **Location:** As a user, I can share a location and view a shared track as
  readable rows. (Rust-owned `location_track_point_rows`; Flutter location
  share/track screens; TUI location track rendering)

## Quality expectations
- TUI and Flutter expose the same core behavior where platform-appropriate; Rust
  owns protocol/policy/formatting rules.
- As a developer, tests for these flows are idempotent and run in CI. (Rust
  unit/integration tests, Flutter widget tests, TUI integration tests)
- As a developer, usage-simulation tests exercise realistic key/mouse/UI flows.
  (`tui_integration.rs` mixed-tab session simulation, Flutter DM/group/broadcast
  session tests)
