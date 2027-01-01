# User stories (current)

Concise, user-visible stories for the supported surfaces (TUI + Flutter native;
the web frontend is a display client over the same Rust node). This is not a
full spec; behavior details live in code and linked docs. Historical/closed
stories with acceptance criteria live in
[`archive/2026-04-17_user_stories.md`](archive/2026-04-17_user_stories.md).
Open engineering/product work lives in [`backlog.md`](backlog.md).

## Messaging
- **Broadcast chat:** As a user, I can send a message to connected peers and see
  broadcast history, sender labels, replies, edits, reactions, delivery ticks,
  unread state, and attachments. (Flutter broadcast/chat widget tests incl.
  session send/receive/receipt and select-copy/delete/cancel-delete
  simulations; TUI transcript/render tests)
- **Copy transcript:** As a user, copied chat selections include sender, quoted
  reply (when present), message body, edited marker, and timestamp. Successful
  copy shows a count notice; if copying messages or logs fails, I see an error.
  (Flutter copy-selection/failure tests; TUI transcript/copy tests)
- **Direct messages (DM):** As a user, I can open a DM with a contact/device,
  send/receive direct messages, see history, reply/quote, edit/delete my own
  local copies, react, and see delivery/typing state (typing clears on
  disconnect or when a message arrives). (`messages_test.dart`,
  `dm_chat_session_test.dart`, TUI DM/message handler + delete-flow usage-simulation tests)
- **Send failure feedback:** As a user, when sending fails I see an error and my
  draft is kept so I can retry. (Flutter DM/group/broadcast text+attachment
  send-failure and reply-draft-preserved tests; TUI queue/save failure tests)
- **Group chat:** As a user, I can create/join/leave a group, receive invites,
  send and receive group messages, keep group history in sync, reply/react,
  edit/delete my own local copies, and see unread state. (`group_chat_session_test.dart`
  incl. select-copy/delete simulations, TUI group + delete-flow usage-simulation tests)
- **Local-only delete:** As a user, deleting my sent message or local share
  removes it only on this device after a clear confirmation (count-aware for
  message selection); other peers keep their copies and no retraction is sent.
  (messages delete-flow integration test, shared delete/share-delete notice/title
  web-dispatch cases, Flutter delete-dialog usage-simulation test, TUI delete
  prompt tests)
- **Unread banner:** As a user, when new messages arrive while scrolled up, I
  see a clear unread count and can jump to the latest messages. (TUI unread
  banner render/label tests; Flutter `messages_test.dart`,
  `dm_chat_session_test.dart`, `group_chat_session_test.dart`; unread count
  label sourced from Rust API)
- **Reactions:** As a user, I can react to messages with quick/custom emoji and
  see reaction counts update in chat views. (Rust reaction validation/tests;
  Flutter/TUI reaction UI)

- **Read receipts (opt-in):** As a user, I can enable read receipts in Settings
  and, when enabled, mark DMs/group messages as seen and see read (seen) state
  in addition to delivery. Read receipts are off by default and no seen receipt
  is sent while disabled. (Rust receipt kind/policy/query tests; Flutter DM/group
  seen-tick tests; TUI receipt summary/render tests)
- **Empty chat states:** As a user, an empty broadcast/DM/group chat shows a
  clear placeholder. (TUI render tests; Flutter chat screens use Rust-owned
  placeholder strings)
- **Validation feedback:** As a user, invalid group/share/network/nickname input
  shows a clear error and keeps my entered text so I can correct it. (Flutter
  dialog/inline-error tests; TUI prompt tests)
- **Message search:** As a user, I can search the stored history of the
  conversation I have open (broadcast, DM or group) and jump to a match; the
  matches are formatted by Rust from the same transcript rules (sender label,
  attachment chip, edited/e2e markers) in both frontends. (Rust
  messages/groups search unit tests + facade test; TUI search-state, key-map
  and overlay render tests; Flutter `chat_search_test.dart` incl. the
  blank-query, empty-result and failure paths)

- **Location sharing:** As a user, I can share a one-off or continued location
  in a DM with selected devices of my account; the app validates cadence/expiry
  and renders canonical location/track text (web/TUI/Flutter share Rust-owned
  rules). (location Rust tests; web location dispatch tests; Flutter location
  util tests)

## Identity, contacts & safety
- **Identity/account:** As a user, my install has a local identity and can be
  bound to a user account; I can see my user id/bound devices in Settings/Info.
  (identity tests; Flutter settings/TUI Info)
- **Contacts search:** As a user, I can filter Contacts by a case-insensitive
  query matching contact id/name or any device peer id/display name; clearing
  the query restores the full roster. (Rust `contacts::contact_matches_fields` /
  `mobile_api::filter_contacts` contract tests; TUI contacts search simulation;
  Flutter contact list uses the same Rust-owned rule with local fallback)
- **DHT/discovery mode:** As a user, I can choose DHT/discovery mode
  (Off/Public/Private) in Settings (and in Flutter's first-run setup) and see
  the same Rust-owned mode subtitle in TUI and Flutter/web. (Rust fmt/API/web
  contract tests; Flutter settings/public_dht widget tests; TUI render test)
- **Device linking:** As a user, I can link another device to my account via a
  signed device-binding intro/claim flow, and I get a clear prompt/confirmation
  when a binding is received. (Rust identity/device-binding tests; Flutter
  device-binding prompt tests; TUI device-binding prompt)
- **Contacts/Peer Info:** As a user, I can see contacts/devices grouped into
  Friends, Friend requests, and Discovered peers sections (friends first),
  filter them by name or id, see a clear empty/no-match state (shared across TUI/Flutter/web), open Peer Info,
  inspect name origin/stats/connection quality, and manage local or contact
  nicknames. Pending friend requests show the sender and can be accepted/declined.
  (Flutter contact list section/search/empty-state widget tests; TUI render/click
  section+search+empty-state tests; `friends_first` contact grouping test;
  shared sort/filter parity integration tests; web dispatch sort/filter and
  contacts-empty-placeholder cases)
- **Friend request / direct invite:** As a user, I can send/accept a signed
  friend request or direct-address invite so a known peer can connect without
  guessing. Generating an invite copies it to the clipboard and shows a
  Rust-owned copied notice; rejected invites show the same Rust-owned error
  across frontends. (Rust friend_request/direct_invite + fmt notice tests; web
  dispatch notice coverage; TUI Ctrl+G/Ctrl+V usage-simulation tests; Flutter
  direct-invite tests)
- **Friend request / direct invite:** As a user, I can send/accept a signed
  friend request or direct-address invite so a known peer can connect without
  guessing. Generating an invite copies it to the clipboard and renders a QR
  code for scanning; scanning (or pasting) feeds the same Rust-verified accept
  flow, a cancelled scan does nothing, and rejected invites reopen with a
  Rust-owned error across frontends. (Rust friend_request/direct_invite +
  fmt/roundtrip notice tests; web dispatch notice coverage; TUI Ctrl+G/Ctrl+V
  usage-simulation tests; Flutter generate/scan/cancel widget usage-simulation
  tests)
- **Blocked peers:** As a user, blocked peers remain visible but marked, and
  blocked traffic is rejected at the swarm boundary. (Rust blocklist
  enforcement; Flutter/TUI markers)

## Files, shares & location
- **Attachments:** As a user, I can attach/open files and share attachments in
  chats. (files/share lanes, Flutter attachment tests)
- **File shares:** As a user, I can create/bind/snapshot/publish/accept shares
  and manage manifests/grants from supported frontends. (Flutter share screens;
  TUI shares tab/tests)
- **Share discovery:** As a user, I can discover shares offered by a connected
  peer and explicitly add one. (Flutter share discovery; TUI Shares
  `f`/`j`/`k`/Enter; `share_discovery_test.dart`, shares tests)

- **Share peer selection:** As a user, share network/publish/discovery actions
  target a connected peer from a canonical Rust-sorted list (preferred peer kept
  when still connected, otherwise first). Flutter async share actions resolve the
  peer via the shared Rust NodeApi rule with a local canonical fallback; the TUI
  keeps the preferred peer on connected-set churn. (Rust selectConnectedPeer/sort
  tests; web dispatch case; Flutter share peer util/widget tests; TUI share-peer
  clamp logic)
- **Share empty states:** As a user, share list/detail/discovery views show
  clear empty-state, no-manifest, no-peers, and last-event labels (Rust-owned)
  across frontends. (TUI shares render tests; Flutter share
  list/detail/discovery/network widget tests; web dispatch integration tests)
- **Share visibility feedback:** As a user, changing a share's visibility or
  public-write setting shows a clear Rust-owned success/error notice in
  supported frontends. (TUI share visibility action; Flutter share detail
  visibility widget test; fmt/web dispatch tests)
- **Share publish feedback:** As a user, share rename/snapshot/deletion publish
  actions show clear Rust-owned submission or peer-required/error notices across
  supported frontends. (Flutter share publish/detail widget + fake-API tests;
  TUI share actions; web dispatch/fmt tests)
- **Share deletion:** As a user, I can delete a local share copy after explicit
  confirmation; the share record/entries/grants are removed locally while bound
  files and stored blobs remain, and peers that already accepted the share keep
  their copy. (Flutter share detail delete dialog; TUI Shares `D` confirm)
- **Location:** As a user, I can share a device-scoped location and view a
  shared track as readable rows. (Rust-owned `location_track_point_rows`;
  Flutter location share/track screens; TUI location track rendering)

## Calls, network & settings
- **Calls:** As a user, I can start/accept/decline/end a call; media transport
  is Rust-owned and platform adapters provide mic/speaker where available.
  (call session/media tests; Flutter call screen; TUI call overlay)
- **Network control:** As a user, I can see network details/peer quality
  (including AutoNAT/relay/DCUtR status, relay circuit listen addresses, and
  UPnP/NAT-PMP/PCP port-mapping status when present), configure
  LAN-only/public-DHT/bootstrap/relay peers, and dial/lookup by address or peer
  id. (network config/net_diag/port-mapping fallback tests; Settings/Info UI)
- **First-run setup:** As a user, on first run I can choose a DHT/discovery mode
  and (on remote-transport hosts) a database encryption mode before startup.
  (Flutter first-run setup dialog tests)
- **Notifications:** As a user, I get desktop/mobile/browser notifications for
  relevant activity with focus-suppression and configurable settings.
  (notifications tests; platform adapters)
- **Appearance:** As a user, I can choose a theme/accent and see the same
  Rust-owned options across frontends. (theme settings tests; Flutter Settings;
  TUI Settings)
- **Logs:** As a user, I can view, copy, and clear logs from the UI, and I get a
  clear empty/error notice when there is nothing to copy or an action fails.
  (Flutter log tab tests; TUI log view/keys; Rust-owned log notices)
- **Database encryption mode:** As a user, I can see and change the local
  database encryption mode (when supported by the build) from supported
  frontends. (DB encryption tests; Settings UI)

## Diagnostics & logs
- **Logs:** As a user, I can inspect recent logs, see the current log count,
  and copy/clear logs from both frontends. An empty log view shows a clear
  Rust-owned placeholder; copy-all shows the same Rust-owned copied or
  nothing-to-copy notice in TUI and Flutter. (TUI Log tab, `Ctrl+C` copy-all /
  `c` clear usage-simulation tests; Flutter Log tab widget tests for
  copy/clear/empty/nothing-to-copy)

## Quality expectations
- TUI and Flutter expose the same core behavior where platform-appropriate; Rust
  owns protocol/policy/formatting/validation rules.
- As a developer, tests for these flows are idempotent and run in CI. (Rust
  unit/integration tests, Flutter widget tests, TUI integration tests)
- As a developer, usage-simulation tests exercise realistic key/mouse/UI flows.
  (`tui_integration.rs` mixed-tab session simulation, Flutter DM/group/broadcast
  session tests)

## Quality / safety
- **Idempotent tests:** Automated tests are isolated and repeatable (temp DBs,
  fixed fixtures, no shared mutable global state across cases).
- **Graceful failures:** User-facing failures surface clear notices and keep the
  app usable (no silent drops for send/save/copy/delete flows).

## Interop (experimental)
- **Tox (feature-gated, off by default):** As an operator with the `tox`
  feature enabled, the node can run the local Tox interop service and exchange
  1:1 text with Tox peers through the Rust interop boundary/store (tracked
  msgv3/ACK paths covered by tests). Real Trifa/Trifa Material client smoke
  remains a manual step. (interop store/boundary tests; tox feature tests;
  manual steps in `interop_whatsapp_signal_telegram.md`)
