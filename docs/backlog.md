# Backlog

**Live, open work only.** Everything that ships gets archived — see
[archive/](archive/) for the closed items and their rationale.

This file is the single place to look for "what's next". It merges the two
tracks that used to drift apart: engineering items (dependency lanes, protocol
work) and the product stories from the original user-stories doc.

## How to use this file

- **One item = one commit.** Land the change, then tick the box in the same
  commit. An item with no code change is not done.
- **When an item closes**, move it to [archive/](archive/) and link the commit.
  The closed backlog lives in `archive/2026-09-02_backlog.md` (cross-frontend
  engineering items) and `archive/2026-04-17_user_stories.md` (the product
  stories, with their acceptance criteria).
- **Priorities**: `P0` blocks a release or a correctness guarantee, `P1` is
  planned work, `P2` is polish. Priority is a claim about value, not about
  effort.
- **Blocked** items name the blocker and who can clear it.

---

## P0 — correctness and release blockers

None open. The former sibling-device claim authority item shipped as `ede126b`
and is recorded in
[`archive/2026-11-02_sibling_device_claims.md`](archive/2026-11-02_sibling_device_claims.md).

---

## Blocked

None. (Dioxus frontend was replaced by Flutter and must not be added back; TUI + Flutter are the supported frontends.)

---

## P1 — planned work

### Gate CI properly (CI lane) — **deferred, report-then-fail shipped**

**Decision (2026-11-01): keep CI advisory for now.** The project is early-stage
and exploratory, there is no PR workflow, and the `ci-results` branch is how an
agent without GitHub credentials reads results — a *complete* report from one
push matters more than a red X. Branch protection and a required status check
would be premature.

What shipped instead (`main.yml`):

- every check stays `continue-on-error: true`, so a failing check never skips
  the later ones;
- the results step reads each log's `Exit code:`, leads the timestamped file
  with a `SUMMARY` block, labels sections `[PASS]` / `[FAIL (exit N)]`, and
  writes the fixed-name `.github/ci-results/summary.txt`;
- a final step fails the run when `overall: FAIL`, **after** the results push,
  so the report is on `ci-results` before the run goes red.

Deferred until the project moves to a PR flow:

- branch protection + a required `pipeline` status check (nothing blocks a push
  today — a red run is a signal only);
- pin the CI toolchain to the dev toolchain, or the stable/nightly clippy drift
  will produce false reds the moment the check becomes required.

### Call media transport — **transport shipped; browser + Android + Linux desktop + TUI adapters shipped; iOS/macOS/Windows waived**

The transport half of US-044 shipped: G.711 μ-law voice frames over a dedicated
`/p2p-chat/call-media/1.0.0` lane, with Rust owning the session, jitter buffer
and mute state in `src/call_media.rs`. Both frontends hand raw 16 kHz mono PCM
to Rust and receive decoded PCM back. Full record:
[`archive/2026-11-22_call_media_transport.md`](archive/2026-11-22_call_media_transport.md).

Three Flutter device adapters now exist under
`apps/flutter_app/lib/src/util/call_audio*.dart`, all wired in `CallScreen`:

- **Flutter web browser** — `getUserMedia` + Web Audio capture resampled to
  16 kHz mono i16 frames, and `AudioBufferSourceNode` playback. Raw
  `dart:js_interop`, no new dependencies. Capture needs a secure context
  (HTTPS/localhost), so an HTTP LAN deployment gets playback only plus an
  actionable capture-error line.
- **Android** — `CallAudio.kt` drives `AudioRecord`/`AudioTrack` at the wire rate
  (16 kHz mono, no resampler) over two method channels (commands Dart->native,
  `pcm` events native->Dart). `RECORD_AUDIO` is requested at call start; denial
  still leaves playback running and shows an actionable error. Capture is
  activity-scoped — backgrounding the app ends it rather than leaving the mic
  open (no microphone foreground-service type).

- **Linux desktop (PipeWire)** — `call_audio_platform_linux.dart` drives
  `pw-record`/`pw-play` as child processes with raw 16 kHz mono s16le PCM, so
  no resampling or new dependency is needed. Capture failure leaves playback
  running and shows an actionable error (the same contract as Android). The
  command names are overridable for tests; the adapter is selected only on
  native Linux (`Platform.isLinux`) and never enters the web build.

- **TUI (opt-in)** — `src/bin/tui/call_audio.rs` drives `cpal`
  capture/playback on a dedicated thread, resampling the device rate to the
  16 kHz mono wire format and back. It lives behind the new `tui-audio`
  feature, which is deliberately **not** in `default` or `tui`: without it the
  TUI compiles a no-op handle (the frame counter remains the transport signal),
  and the headless server and Android library compile no audio code or `cpal`
  dependency at all. `scripts/build-all.sh --tui-audio` enables it for the TUI
  only and builds the server separately; Linux needs `libasound2-dev`.

Rust still owns framing, jitter and mute in every case; the adapters only move
PCM.

Waived (device adapters, not protocol work — iOS/macOS/Windows need platform audio plugins):

- **iOS / macOS / Windows Flutter audio** — `call_audio_platform.dart` falls
  back to a no-op stub on these native targets; they get transport only. Linux
  desktop now has a real PipeWire adapter.
- **Background mic on Android** — would need a microphone-type foreground
  service (and its notification), deliberately not part of the activity-scoped
  adapter.
- The `calls` Cargo feature is still **empty** — signaling and transport are
  both un-gated. Do **not** gate either behind it; that happened once and was
  corrected.

### File shares / folder sync UI — **Rust core, both frontends' list/detail/grant editor, creation, discovery, network actions, deletion publishing, native folder binding/snapshot and native/TUI add-file shipped; web rejects server-local paths**

The Rust core landed in `7dfaefe` (domain, DB, ACLs) and the share-lane
follow-up (`/p2p-chat/shares/1.0.0` wire protocol, swarm handlers, events, GC
hook). Full design and invariants: [`files_attachments.md`](files_attachments.md).

Shipped in core:

- private shares keyed on verified `user_id` device bindings, with per-user
  read-only/read-write grants; public shares are readable by any connected peer
  and write is opt-in;
- versioned `ShareManifest`s over the existing content-addressed blob store,
  with `base_revision` rejection of stale writes;
- snapshots and manual refresh only — no background filesystem watcher in the
  first version;
- path validation (no absolute paths, `..`, symlink escapes), apply only to a
  bound real local folder, and deletion only of previously tracked files;
- blocklist-gated `request_response` lane, fail-closed ACLs, and deferred
  application once all manifest blobs arrive.

Shipped after the core:

- FRB/web facade parity for create/list/bind/delete/snapshot/grants, manifest
  load/save, explicit file adds, offer acceptance and the four share commands, mirrored in the Dart
  `NodeApi`/`FrbNodeApi`/`HttpNodeApi` transports. Web clients cannot pass a
  server-local path; `bindShare` is rejected outright (a null root could clear a
  native binding), and only native installs can snapshot a folder. Share objects
  use an explicit camelCase DTO boundary (`src/shares_json.rs`) for the web and
  mobile event transports, keeping the domain/wire types snake_case;
- correctness hardening: received manifests are monotonic (a lower revision or
  unknown share is rejected) and an equal revision is accepted only for a
  byte-identical re-fetch (different content at the same revision is a conflict),
  `accept_submitted_manifest` resolves the ACL and checks the base revision on
  the write transaction's connection so a revoke cannot slip between check and
  write, untrusted offers can no longer rewrite the ACL, root or revision of a
  share we own/bound/have materialised, and an offered owner claim is stored only
  as a local marker until Rust resolves the serving/publishing peer to that exact
  user — owner shortcuts, visibility toggles and re-advertising ignore markers,
  and publish upgrades happen inside the submission transaction. Manifests with
  all blobs local apply immediately, blob-arrival applies are attributed to the
  delivering peer, `delete_share` is transactional and drops in-flight applies,
  and a failed file install no longer strands a `.part` staging file;
- wire-level coverage for offer → list → manifest → stale rejection → retry
  with the refreshed revision, plus unit coverage for grant revocation,
  superseded/deferred applies, disconnect cleanup, spoofed offers, manifest
  rollbacks, immediate applies and staging-file cleanup;
- a read-only Flutter/web share list and detail route (Settings → File shares),
  refreshed from `share_*` events over the existing `NodeApi` facade; the detail
  page shows overview, private-share grants and manifest files. Widget tests
  cover both routes without FFI. Record:
  [`archive/2026-11-24_flutter_readonly_shares_ui.md`](archive/2026-11-24_flutter_readonly_shares_ui.md).
- a private-share permission editor on that detail route (add/revoke grants with
  the canonical `readonly`/`readwrite` modes, inline failures), wired through
  the existing `NodeApi` grant methods on both transports. Its callbacks are
  optional, so the route stays read-only in FFI-free widget tests; widget
  coverage includes add, revoke, empty-ID and failure paths. Record:
  [`archive/2026-11-24_flutter_share_grant_editor.md`](archive/2026-11-24_flutter_share_grant_editor.md).
- detail-level network actions on the same route: re-request the manifest and
  re-advertise a canonical offer from a selected connected peer. The first pass
  rebuilt the offer in Dart (never with the local owner sentinel), stale peer
  selections reset when the roster changes, and failures appear inline. Record:
  [`archive/2026-11-26_flutter_share_network_actions.md`](archive/2026-11-26_flutter_share_network_actions.md).
- peer-share discovery from the share list: ask a connected peer for its
  offers, keep them keyed by peer/share id in a notifier, and explicitly accept
  one into the local list. The advertised owner is shown as unverified;
  malformed event payloads are dropped. Record:
  [`archive/2026-11-26_flutter_share_discovery.md`](archive/2026-11-26_flutter_share_discovery.md).
- manifest-deletion publishing on the detail route: select files to remove from
  a loaded manifest and submit the next revision to a connected peer through
  `publishShareSnapshot` with the loaded revision as `baseRevision`. Stale
  manifests and selections are blocked client-side, while Rust remains the ACL
  and optimistic-concurrency authority. Record:
  [`archive/2026-11-26_flutter_share_publish.md`](archive/2026-11-26_flutter_share_publish.md).
  Deletion revisions are now built by `shares::manifest_with_deletions` through
  FRB/web `reviseShareManifestForDeletion`; Dart only passes the share id and
  selected paths. Record:
  [`archive/2026-11-27_rust_owned_share_deletion_revisions.md`](archive/2026-11-27_rust_owned_share_deletion_revisions.md).
- a TUI Shares tab (after Settings): a selectable list with each share's
  kind/write flag, owner, local root, revision, private-share grants and
  manifest files, plus a "Last event" line fed by
  `share_offered`/`share_updated`/`share_rejected`. `r` re-reads
  `shares::list_shares()` and `list_all_grants()`; events also reload and leave
  a notice, never a second manifest apply. Record:
  [`archive/2026-11-26_tui_readonly_shares_tab.md`](archive/2026-11-26_tui_readonly_shares_tab.md).
- a TUI private-share grant editor matching Flutter's: `a` adds/upgrades a
  grant (`Tab` toggles canonical `readonly`/`readwrite`), `x` revokes the
  highlighted grant (`Ctrl+Up`/`Ctrl+Down` moves the grant cursor), and `Enter`
  commits through `shares::set_grant`/`remove_grant` while `Esc` cancels. A
  revoke stores its target user id in the prompt, so the prefilled text is
  confirmation only; changing shares resets the grant cursor. Real key/mouse
  sessions cover both prompts, cursor isolation, validation failures, DB
  effects and prompt pointer ownership. Record:
  [`archive/2026-11-27_tui_share_grant_editor.md`](archive/2026-11-27_tui_share_grant_editor.md).
- canonical share visibility/write setters with owner-only toggles in both
  frontends: `shares::set_visibility` normalises `public_write` and refuses
  peer-owned shares; FRB/web `setShareVisibility` resolves the local owner,
  TUI uses `p`/`w`, and Flutter's detail route shows owner-only controls that
  keep the returned row. Record:
  [`archive/2026-11-27_share_visibility_toggles.md`](archive/2026-11-27_share_visibility_toggles.md).
- Rust-owned share re-advertising: `api::readvertise_share` rebuilds the
  canonical offer and sends it to one peer; the raw `sendShareOffer` FRB/web
  binding is gone and all Dart transports pass only share and peer IDs. Record:
  [`archive/2026-11-27_rust_owned_share_readvertise.md`](archive/2026-11-27_rust_owned_share_readvertise.md).
- TUI share network actions: `Left`/`Right` selects a connected peer from the
  canonical sorted list, `m` requests that peer's manifest, and `o` rebuilds a
  canonical offer in Rust before advertising it. The selection is clamped on
  connect/disconnect, and modal editors keep the keys. Record:
  [`archive/2026-11-27_tui_share_network_actions.md`](archive/2026-11-27_tui_share_network_actions.md).
- TUI share creation: `c` opens a modal name prompt and commits a private,
  read-only share through canonical `shares::create_share`. No local root is
  captured, invalid names keep the text open, and the new row is selected after
  the store reload. Record:
  [`archive/2026-11-27_tui_share_creation.md`](archive/2026-11-27_tui_share_creation.md).
- TUI manifest-deletion publishing: `Ctrl+Left`/`Ctrl+Right` moves a separate
  manifest cursor, `d` toggles a deletion mark, and `Ctrl+D` submits the marked
  paths as the next revision to a connected peer. The base revision comes from
  the cached manifest, the candidate is rebuilt by `shares::manifest_with_deletions`,
  and `shares::manifest_matches_share` plus a canonical-store revision check
  block stale writes before a command is queued. Record:
  [`archive/2026-11-27_tui_share_deletion_publishing.md`](archive/2026-11-27_tui_share_deletion_publishing.md).
- TUI share discovery: `f` asks the selected connected peer to list shares,
  `j`/`k` move a transient discovered-offer cursor and `Enter` accepts the
  highlighted offer through `shares::accept_offer`. Offers are deduplicated by
  `(peer, share id)` in Rust, never persisted until accepted, and keep an
  advertised owner claim as a local-only marker. Record:
  [`archive/2026-11-27_tui_share_discovery.md`](archive/2026-11-27_tui_share_discovery.md).
- TUI share folder workflow: `b` opens a modal folder editor that captures the
  selected share id, prefills its current root and stores a canonical absolute
  path (or clears the binding on an empty line); `s` snapshots the bound folder
  into the next revision, and `u` submits a fresh, non-initial cached manifest to
  the selected peer with the previous revision as the base. Invalid roots keep
  the prompt open, modal keys cannot retarget it, and Rust owns validation, blob
  storage, ACLs and stale-write rejection. Record:
  [`archive/2026-11-27_tui_share_folder_binding.md`](archive/2026-11-27_tui_share_folder_binding.md).
- Flutter/web share creation: the File shares list has a "Create private share"
  action mirroring the TUI's `c` — rootless, private and read-only, with Rust
  owning name validation and owner resolution. The name dialog reports Rust's
  error in place and the list reloads on success; binding a folder and taking a
  native snapshot stay native-only. Record:
  [`archive/2026-11-27_flutter_web_share_creation.md`](archive/2026-11-27_flutter_web_share_creation.md).
- Flutter/web share deletion: the detail page has a confirmed "Delete share"
  action calling the existing `deleteShare` facade on both transports. Rust
  owns the one-transaction removal of the share row, entries and grants while
  keeping the bound folder and blobs; the detail route pops on success and a
  `ValueNotifier` refreshes the list route that is already open. Record:
  [`archive/2026-11-27_flutter_web_share_deletion.md`](archive/2026-11-27_flutter_web_share_deletion.md).
- TUI local share deletion: `D` opens a confirmation that captures the selected
  share id, and `y`/Enter calls the same canonical `delete_share` facade; any
  other key cancels. The prompt owns keyboard and mouse, the list reloads with a
  visible notice, and no swarm command is queued (peers keep their copies). A
  failed delete shows the error and keeps the confirmation armed for retry,
  matching Flutter's detail dialog.
  Record:
  [`archive/2026-11-27_tui_local_share_deletion.md`](archive/2026-11-27_tui_local_share_deletion.md).
- Native Flutter folder workflow: the share detail route exposes Bind folder,
  Clear binding and Snapshot folder on in-process transports. The OS directory
  picker is an injected seam; Rust canonicalises the root, stores blobs and
  bumps the manifest revision through the existing `bindShare`/`snapshotShare`
  facade, and the browser hides the actions because it cannot supply a
  server-local path. Record:
  [`archive/2026-11-28_native_share_folder_ui.md`](archive/2026-11-28_native_share_folder_ui.md).
- Flutter share snapshot publishing: the detail route's publish section submits
  the cached manifest with `revision - 1` as its base, alongside the existing
  deletion revision; revision `0` has no previous version and is disabled. Rust
  still owns ACLs and stale-base rejection, and the browser can publish (but
  not create) a snapshot. Record:
  [`archive/2026-11-29_flutter_share_snapshot_publish.md`](archive/2026-11-29_flutter_share_snapshot_publish.md).
- Rust-owned file-size labels for share manifests: `ShareEntry` derives
  `size_label` from the same `files::format_file_size` that renders attachment
  chips, skips it on the p2p/stored wire and recomputes it on deserialize, and
  Flutter's share detail/publish routes display the label instead of raw bytes.
  Record:
  [`archive/2026-11-29_rust_owned_share_size_labels.md`](archive/2026-11-29_rust_owned_share_size_labels.md).
- Rust-owned share-event notices: `shares::event_notice` is the one formatter
  behind the TUI Shares "Last event" line and a new `SwarmEventJson.notice`
  field; Flutter's File shares route renders that line verbatim over both
  transports. Record:
  [`archive/2026-11-29_rust_owned_share_event_notices.md`](archive/2026-11-29_rust_owned_share_event_notices.md).
- Discovered-share parity: Flutter's merge mirrors Rust's empty-share-id guard
  and the discovery row shows the advertised share id like the TUI. Record:
  [`archive/2026-11-29_discovered_share_parity.md`](archive/2026-11-29_discovered_share_parity.md).
- Rust-owned last-connection fallback: Settings reports the newest known peer
  after a restart instead of "Never", with label and timestamp resolved in
  Rust on both transports. Record:
  [`archive/2026-11-29_last_connection_restart_fallback.md`](archive/2026-11-29_last_connection_restart_fallback.md).
- Bound-device display names: Flutter Settings renders the same canonical
  Rust-resolved name as the TUI while taps still target the peer ID. Record:
  [`archive/2026-11-29_bound_devices_display_name_parity.md`](archive/2026-11-29_bound_devices_display_name_parity.md).
- Rust-minted disconnect clock: `PeerDisconnected` carries the close-time
  timestamp and `SwarmEventJson` carries one canonical `LastConnection` DTO, so
  both frontends render the same label and clock with no Dart-side time math.
  Record:
  [`archive/2026-11-29_rust_minted_disconnect_clock.md`](archive/2026-11-29_rust_minted_disconnect_clock.md).
- Typed share-offer events: `share_offered` carries a Rust-built `ShareOffer`
  DTO instead of JSON in `content`, so Flutter no longer decodes a Rust-built
  JSON string (web still gets camelCase through the canonical view). Record:
  [`archive/2026-11-29_typed_share_offer_event.md`](archive/2026-11-29_typed_share_offer_event.md).
- Share events carry no serialized payload: `share_updated`/`share_rejected`
  dropped their unused JSON-in-`content` blobs, leaving the Rust notice and
  typed offer as the whole event contract. Record:
  [`archive/2026-11-29_share_events_drop_json_payloads.md`](archive/2026-11-29_share_events_drop_json_payloads.md).
- Web dispatch drift guard at full coverage: `dialPeer` and `isPeerBlocked`
  joined the parameterized-router assertions, closing the last two gaps the
  exhaustive FRB↔web audit found. Record:
  [`archive/2026-11-29_web_dispatch_guard_full_coverage.md`](archive/2026-11-29_web_dispatch_guard_full_coverage.md).
- Location tracks apply the DM history cap to the newest rows: the loader now
  selects DESC + `LIMIT` before sorting by the sender's embedded timestamp, so
  busy peers no longer lose their freshest samples. Record:
  [`archive/2026-11-29_location_track_newest_cap.md`](archive/2026-11-29_location_track_newest_cap.md).
- Group chat keeps rows appended during an in-flight history reload: the
  stale snapshot is merged by id instead of clobbering live sends, and async
  reply/send paths check `mounted` before touching widget state. Record:
  [`archive/2026-11-29_group_chat_reload_race.md`](archive/2026-11-29_group_chat_reload_race.md).
- TUI receipts classify DB-known DMs from SQLite before falling back to the
  live in-memory id queues, so restart-era acks tick in the DM and persist with
  `kind = 1`. Record:
  [`archive/2026-11-29_tui_receipts_uses_db_kind.md`](archive/2026-11-29_tui_receipts_uses_db_kind.md).
- DM history loads even after a live message created the transcript: a separate
  marker tracks the actual SQLite load, and live rows merge into the snapshot
  by wire id so earlier sessions stay visible exactly once. Record:
  [`archive/2026-11-29_dm_history_after_live_message.md`](archive/2026-11-29_dm_history_after_live_message.md).
- Sending a DM pins that conversation pane to the tail and clears its unread
  marker, matching group and broadcast sends. Record:
  [`archive/2026-11-29_outgoing_dm_jumps_to_tail.md`](archive/2026-11-29_outgoing_dm_jumps_to_tail.md).
- Direct-tab scroll panes and typing cleanup are owned by `AppState`: every open
  path seeds both maps, both close paths clear typing, and input self-heals a
  missing entry. Record:
  [`archive/2026-11-29_dm_tab_scroll_and_close_state.md`](archive/2026-11-29_dm_tab_scroll_and_close_state.md).
- Call media teardown invalidates an in-flight start, so a hang-up during the
  Rust or device open cannot leave the microphone live or forward stale PCM.
  Record:
  [`archive/2026-11-29_call_media_teardown_generation.md`](archive/2026-11-29_call_media_teardown_generation.md).
- The final inline library test modules moved to the canonical `#[path]` layout
  without changing test logic. Record:
  [`archive/2026-11-29_last_inline_test_modules.md`](archive/2026-11-29_last_inline_test_modules.md).
- Flutter chat composers allow one save at a time, preserve text typed during a
  save, invalidate older reply drafts with a generation counter and check
  `mounted` before touching disposed screens. Record:
  [`archive/2026-11-29_flutter_chat_send_lifecycle.md`](archive/2026-11-29_flutter_chat_send_lifecycle.md).
- The Settings nickname dialog owns its controller for the route's lifetime,
  ignores late saves after Cancel and blocks repeat submissions while one write
  is in flight. Record:
  [`archive/2026-11-29_flutter_nickname_dialog_lifecycle.md`](archive/2026-11-29_flutter_nickname_dialog_lifecycle.md).
- The Settings direct-invite and dial dialogs own their controllers for the
  route's lifetime, so an exit transition cannot rebuild a disposed field, and
  the dial prompt no longer leaks its controller or swallows a rejected
  multiaddr. Record:
  [`archive/2026-12-03_flutter_direct_invite_dialogs.md`](archive/2026-12-03_flutter_direct_invite_dialogs.md).
- The dial, direct-invite and chat edit prompts share one
  `OwnedTextPromptDialog`; the edit dialog no longer leaks a controller and an
  empty edit still shows its notice. Record:
  [`archive/2026-12-04_flutter_prompt_dialog_controller.md`](archive/2026-12-04_flutter_prompt_dialog_controller.md).
- Reaction chips target the message's stable wire id, so an in-flight reorder or
  delete cannot misapply Rust's canonical chips; the custom-reaction dialog owns
  its controller and ignores repeat submits. Record:
  [`archive/2026-11-29_flutter_reaction_lifecycle.md`](archive/2026-11-29_flutter_reaction_lifecycle.md).
- Flutter share detail/discovery routes follow Home's live connected peers and
  canonical share rows: pickers keep only a preference resolved against the
  current set, and the open detail view tracks revision changes and Rust's
  `Last event` notice. Record:
  [`archive/2026-11-29_flutter_share_live_state.md`](archive/2026-11-29_flutter_share_live_state.md).
- A live share-row notice cannot be undone by a slower read of the previous
  revision: the detail route generation-guards its manifest/grant loads. Record:
  [`archive/2026-11-29_flutter_share_detail_reload_race.md`](archive/2026-11-29_flutter_share_detail_reload_race.md).
- The TUI refreshes its cached Groups rows as soon as an invite is accepted, so
  the joined group appears without waiting for a message or manual refresh,
  matching Flutter's accept path. Record:
  [`archive/2026-11-29_tui_group_invite_refresh.md`](archive/2026-11-29_tui_group_invite_refresh.md).
- Flutter refreshes Home's roster after every successfully persisted broadcast
  or DM, including nickname-less envelopes, and sequence-guards concurrent
  loads so a stale snapshot cannot overwrite a newer one. Record:
  [`archive/2026-11-29_flutter_home_roster_refresh.md`](archive/2026-11-29_flutter_home_roster_refresh.md).
- Location sharing stops in-flight work on dispose: no sensor/network/timer work
  resumes after teardown, a continued session owes one final marker, and
  adapter close plus `onFinished` happen exactly once. Record:
  [`archive/2026-11-29_flutter_location_session_teardown.md`](archive/2026-11-29_flutter_location_session_teardown.md).
- Open Flutter Peer Info and Group Chat routes follow Home's live roster/group
  snapshots instead of constructor rows, with group writes sequenced so a stale
  load cannot evict a newer invite. Record:
  [`archive/2026-11-29_flutter_live_detail_routes.md`](archive/2026-11-29_flutter_live_detail_routes.md).
- TUI Shares tab action for adding explicit local files: `A` opens a
  captured-target path prompt and calls `shares::add_files_to_share`. The helper
  accepts one or more arbitrary readable regular files, keeps relative paths
  for sources inside the bound folder and flattens other sources to a validated
  basename. It rejects symlinked components, unsafe paths, entry-cap overflows
  and stale/missing cached manifests, stores blobs, replaces duplicate manifest
  paths, bumps the revision and reloads the list with a visible notice. Rejected
  paths keep the prompt text, and a reload or cursor move cannot retarget the
  write. No local account-owner check is applied because staging bytes is
  harmless and the receiving peer enforces the share ACL on publish. Records:
  [`archive/2026-11-29_tui_share_add_file.md`](archive/2026-11-29_tui_share_add_file.md)
  (original bound-folder scope) and
  [`archive/2026-11-29_tui_share_add_files.md`](archive/2026-11-29_tui_share_add_files.md)
  (current arbitrary-path, multi-file helper).
- Native Flutter explicit-file add: the share detail route exposes an
  "Add files" action on in-process transports, backed by an injected file picker
  seam and canonical Rust `addFilesToShare` validation/manifest bumping. The web
  transport rejects server-local paths; the browser remains a display client.
  Native file/directory picker failures are surfaced inline and release the
  busy state so the operator can retry.
- Optional symlink override for explicit share file adds — **done 2026-12-02**:
  `shares::add_files_to_share`/`addFilesToShare` reject symlinked components and
  final symlink nodes by default, but frontends can pass an explicit
  user-confirmed `allow_symlinks` override after warning that bytes may come from
  outside the apparent folder. The override bypasses only symlink-specific
  checks; Rust still requires a readable regular final target and keeps
  manifest-path validation, stale/missing manifest checks, entry cap,
  hashing/storage and revision bump unchanged. TUI shows a confirmation prompt
  and retries on `y`/Enter; Flutter shows a native warning dialog and retries;
  web exposes the same API field for parity but still rejects server-local paths
  because browsers cannot name them and cannot reliably detect symlinks before
  upload.

The two-node blob-pull → apply test shipped with separate per-thread databases
and blob stores; see
[`archive/2026-11-24_two_node_share_blob_pull.md`](archive/2026-11-24_two_node_share_blob_pull.md).

### Public bootstrap nodes (US-050) — **shipped**

All stages (Kademlia + Identify, NAT traversal, network details view, public
IPFS DHT) and all three follow-ups (config surface, relay reservation
triggering, AutoNAT-driven addressing) have shipped. The full record is in
[`archive/2026-11-12_public_bootstrap_discovery.md`](archive/2026-11-12_public_bootstrap_discovery.md);
the manual one-off dial (US-053) and the network-peer config surface have their
own archive entries.

---

## P2 — polish

### Dependency bumps — nothing urgent right now

`cargo audit` exits 0 with three unfixable allowed warnings (`chrono`, `paste`,
`yoke-derive`). The 2026-11-17 round cleared the earlier security advisories:
diesel 2.4.0 widened the SQLite range so `libsqlite3-sys 0.39.1` could land,
alongside `libp2p-gossipsub 0.50.1` and `quinn-proto 0.11.19`. The 2026-11-27
round took the transitive `url 2.5.8 → 2.5.9` patch for RUSTSEC-2026-0592.
The same day's compatibility sweep took the remaining compatible patches,
`clap 4.6.9 → 4.6.10` and `sha2 0.11.1 → 0.11.2`.

`cargo outdated --depth 1` now prints a table again (diesel no longer blocks
the probe) with five direct rows after the 2026-11-22, 2026-11-27 and
2026-12-03 rounds took every compatible patch (`clap`, `unicode-width`,
`sha2`, `ratatui-textarea`). None is a security advisory: two are deliberate
pins (`libp2p-identity` 0.3.0, dev-only `tokio-tungstenite` 0.29), `base64` is
held on libp2p's line, and `chacha20poly1305` / `libsqlite3-sys` are
semver-incompatible majors. Re-run `cargo outdated --depth 1` before assuming
this lane is empty.

Details: [`dependencies.md`](dependencies.md).

### Notification sounds (US-027) and desktop notifications (US-028) — **shipped**

Rust owns the notification payload, policy and display text; the TUI, Android
and browser are thin delivery adapters with one shared focus-suppression rule.
Full record: [`archive/2026-11-21_notifications.md`](archive/2026-11-21_notifications.md).

---

### Database-level at-rest encryption — **steps 1-6 shipped (key mgmt + SQLCipher + migration + TUI UI + Flutter web UI + passphrase + OS keychain); opt-in**

Message bodies, peer data and group state currently live in plaintext SQLite.
At-rest protection should be provided at the **database level** (encrypted
SQLite / SQLCipher-style), not per message — per-message envelopes only protect
individual fields and leave metadata, indexes and the rest of the schema
readable. This is the intended home for "data at rest" protection; the
per-message E2E lane (US-042) is not it.

- **Scope**: choose an encryption approach compatible with the existing
  `sqlite`/`sqlite_bundled` features and the Android/iOS targets; key
  derivation from the install's identity (or a user passphrase); migration of
  existing plaintext databases; interaction with `ensure_columns` and the
  migrations runner.
- **Blast radius**: `db.rs` connection setup, all four cfg variants, the
  `p2p_chat_server`/TUI startup paths, the Flutter/Android DB open path.
- **Decision (user)**: support 4 modes — passphrase (recoverable), OS keychain
  (where available), identity-derived (default), plain text (debugging). Ship
  SQLCipher as a bundled dep so all targets work; migration strategy TBD.
- **Status**: steps 1-6 shipped — key management (11 tests), SQLCipher
  wiring, migration (2 tests), TUI settings toggle (`E` key) + display, Flutter
  web mode selector, passphrase startup wiring (CLI flag + env), OS keychain
  wiring (keyring crate). Config persists to `<db>.enc` sidecar; identity key
  in `<db>.key`. The feature stays opt-in. Enabling it by default remains a
  product/packaging decision (bundled SQLCipher increases build time and
  artifact size).

Analysis of options (for later decision):

- **A. SQLCipher + passphrase** — drop-in AES-256, mature/audited, works on
  all targets. Cost: passphrase UX, migration of plaintext DBs, +1–2 MB bundled
  dep. Best for: maximum protection, user controls the secret.
- **B. SQLCipher + identity-derived key** — same as A but key from the
  Ed25519 account keypair (HKDF); no prompt. Protects against copied-DB
  extraction but not full-device compromise (key recoverable from identity
  file). Cheapest strong option.
- **C. Application-level column encryption** — seal fields in Rust before
  insert. Does **not** protect metadata/indexes (fails the stated goal); high
  blast radius. Not recommended.
- **D. OS/filesystem-level encryption** — zero app code but not app-controlled;
  not portable. Defense-in-depth only.
- **E. SQLCipher + OS keychain** — random key in Keystore/Keychain/Secret
  Service; best UX+security, highest platform code cost; unrecoverable if
  keychain entry lost.

Recommendation: **A or E** for a real product feature (A simplest, E best UX);
**B** for transparent protection with zero UX change. Avoid C and D.

Open decisions needed: (1) key management (passphrase / identity-derived /
keychain), (2) bundled vs. system sqlcipher, (3) migration strategy,
(4) scope (everything vs. bodies only).

---

## Known limitations (by design — not backlog items)

These are deliberate properties of the current architecture. They are recorded
here so they are not mistaken for unfinished work.

| Limitation | Why |
|---|---|
| Group backfill only reaches members that were online | There is no external store-and-forward; a backfill answer is served by a history-holding member that is currently connected. See `archive/2026-09-02_backlog.md` §11.5. |
| No message sync between a user's own devices | A user's devices are separate peers; syncing them needs one of the user's own devices online within the gap window. Out of scope by decision (`archive/2026-09-02_backlog.md` §11). |
| The browser is a display client, never a node | The Rust core is not compiled to WASM. By decision — see [`web_frontend.md`](web_frontend.md). |
| DMs are readable by a store-and-forward holder | US-042 seals DM bodies per recipient; a holder sees only the envelope (see `e2e_encryption.md`). |
| The web frontend's HTTP Basic credentials are not encrypted on the wire | The server has no TLS of its own (it is a LAN display client). Put a TLS-terminating reverse proxy in front for any exposure beyond a trusted LAN; the browser-native credential dialog and the session cookie already keep the secret out of URLs, history and logs. |
| At-rest DB encryption (full) | Steps 1-6 shipped (key management, SQLCipher wiring, migration, TUI toggle, Flutter web selector, passphrase startup wiring, OS keychain wiring) but the feature stays opt-in. Enabling by default is a product decision; OS keychain mode depends on platform keychain availability. Identity-derived and passphrase modes work today. See the P1 item. |
| `cargo outdated` reports five direct rows | Informational (exit 0 by default); none is a security advisory. Two deliberate pins, `base64` held on libp2p's line, and two semver-incompatible majors — see the dependency lane above. |
| Calls have no device audio on iOS / macOS / Windows | The media transport ships (μ-law frames over the calls lane); Flutter web, Android and Linux desktop (PipeWire `pw-record`/`pw-play`) have real mic/speaker adapters, and the TUI has an opt-in `cpal` adapter (`tui-audio`). iOS/macOS/Windows native Flutter targets still have transport only (see US-044 above). |
| Native Flutter desktop builds have only best-effort Linux notifications | The primary desktop path is the browser frontend, which delivers both channels through the WebAudio/`Notification` adapters. Android uses the MethodChannel. The Flutter Linux desktop build now attempts system notifications via `notify-send` and sound via `canberra-gtk-play`/PipeWire sound files (best effort, no permission prompt); other native desktop targets still have no notification adapter. TUI users get bell/OSC 777. |

---

## Closed recently

| Item | When | Where |
|---|---|---|
| Share manifest rename revision is Rust-owned (`reviseShareManifestForRename`); Dart no longer rebuilds the manifest | 2026-12-08 | this commit |
| TUI share-entry rename (`R`) reuses the same Rust revision builder and publish command as Flutter | 2026-12-08 | this commit |
| FRB codegen unblocked on the `UnavailableKeychain` unit struct (empty braced struct) | 2026-12-08 | this commit |
| FRB 2.13.0 regeneration fixed (ChatMessage/group DTO single-path + FRB-friendly name_origin signature); generated bindings compile and Flutter native uses Rust nameOrigin | 2026-12-07 | `61288e7b`, `187a860c`, `99d7cb19` |
| Canonical reply quoted-header exposed via Rust/FRB/web NodeApi (Rust-owned formatting rule) | 2026-12-07 | `db30ca3d` |
| Canonical message sender label exposed via Rust/FRB/web NodeApi (nickname → Me for own → peer-tail → Unknown), plus Dart/UI parity test | 2026-12-07 | `8ca01a36`, `761dfbf5` |
| `src/swarm_handler.rs` group cluster (handle_group_message, handle_backfill_request, publish/subscribe/unsubscribe, build_group_message_with_reply, helpers) extracted into `src/swarm_handler/groups.rs` | 2026-12-07 | `18e8372f` |
| One canonical TUI transcript formatter (`src/transcript.rs`) replaces nine hand-built `{ts} [{sender}] {body}` sites (broadcast/DM/group, live + reload) | 2026-12-07 | `c0d8da11` |
| Web attachmentPath guard test accepts queue-not-running response shape after save | 2026-12-06 | `108b75b4` |
| Flutter reply quote header canonicalized like Rust (newline/length parity) + widget/unit tests | 2026-12-06 | `365df1a1`, `f306ad42` |
| Location track display rows are Rust-owned (Flutter + TUI preview parity) | 2026-12-05 | [`archive/2026-12-05_rust_owned_track_point_rows.md`](archive/2026-12-05_rust_owned_track_point_rows.md) |
| Flutter direct-invite reject keeps the pasted text in place | 2026-12-05 | [`archive/2026-12-05_flutter_direct_invite_retry.md`](archive/2026-12-05_flutter_direct_invite_retry.md) |
| Flutter network-peer reject keeps the address in place | 2026-12-05 | [`archive/2026-12-05_flutter_network_peer_retry.md`](archive/2026-12-05_flutter_network_peer_retry.md) |
| Flutter group-create failure shows inline and keeps the name | 2026-12-05 | [`archive/2026-12-05_flutter_group_create_inline_error.md`](archive/2026-12-05_flutter_group_create_inline_error.md) |
| Flutter nickname/share dialogs show validation inline and keep input | 2026-12-06 | [`archive/2026-12-06_flutter_dialog_inline_errors.md`](archive/2026-12-06_flutter_dialog_inline_errors.md) |
| Testable key-probe decoder + server CLI validation; contradictory DHT flags rejected | 2026-12-04 | [`archive/2026-12-04_untested_surface_coverage.md`](archive/2026-12-04_untested_surface_coverage.md) |
| Shared Flutter text prompt owns its controller; edit dialog no longer leaks one | 2026-12-04 | [`archive/2026-12-04_flutter_prompt_dialog_controller.md`](archive/2026-12-04_flutter_prompt_dialog_controller.md) |
| Dead Dart `PeerMessageStats` mirror removed; `PeerWithStats` is the only stats surface | 2026-12-03 | [`archive/2026-12-03_dead_dart_peer_stats_orphan.md`](archive/2026-12-03_dead_dart_peer_stats_orphan.md) |
| Flutter direct-invite/dial dialog lifecycle + surfaced dial errors | 2026-12-03 | [`archive/2026-12-03_flutter_direct_invite_dialogs.md`](archive/2026-12-03_flutter_direct_invite_dialogs.md) |
| Signed direct-address invites (no DHT) | 2026-12-03 | [`archive/2026-12-03_direct_address_invite.md`](archive/2026-12-03_direct_address_invite.md) |
| `ratatui-textarea` 0.9.5 + `sha2` 0.11.3 (compatible patches, no source change) | 2026-12-03 | `8f1e542` |
| Call-signal kind is a typed enum | 2026-12-01 | [`archive/2026-12-01_call_signal_kind_enum.md`](archive/2026-12-01_call_signal_kind_enum.md) |
| Flutter short ids use the tail rule | 2026-12-01 | [`archive/2026-12-01_flutter_short_id_tail.md`](archive/2026-12-01_flutter_short_id_tail.md) |
| Sender labels use the short-id tail rule | 2026-12-01 | [`archive/2026-12-01_reply_sender_label_tail.md`](archive/2026-12-01_reply_sender_label_tail.md) |
| One shared nickname-only rule | 2026-11-30 | [`archive/2026-11-30_nickname_only_rule_shared.md`](archive/2026-11-30_nickname_only_rule_shared.md) |
| Nickname-only persistence guard | 2026-11-30 | [`archive/2026-11-30_nickname_only_persist_guard.md`](archive/2026-11-30_nickname_only_persist_guard.md) |
| Nickname-only group message guard | 2026-11-29 | [`archive/2026-11-29_nickname_only_group_message_guard.md`](archive/2026-11-29_nickname_only_group_message_guard.md) |
| Verified friend-request proof notice | 2026-11-29 | [`archive/2026-11-29_verified_friend_request_notice.md`](archive/2026-11-29_verified_friend_request_notice.md) |
| Duplicate legacy TUI test module removed | 2026-11-29 | [`archive/2026-11-29_duplicate_tui_test_module_removed.md`](archive/2026-11-29_duplicate_tui_test_module_removed.md) |
| Android location-update cleanup fixed | 2026-11-29 | [`archive/2026-11-29_android_location_cleanup_fix.md`](archive/2026-11-29_android_location_cleanup_fix.md) |
| Test-only DM tab accessor removed | 2026-11-29 | [`archive/2026-11-29_dm_tab_accessor_removed.md`](archive/2026-11-29_dm_tab_accessor_removed.md) |
| Public-DHT signed account proofs | 2026-11-29 | [`archive/2026-11-29_public_dht_account_proof.md`](archive/2026-11-29_public_dht_account_proof.md) |
| Unverified account-hint notice parity | 2026-11-29 | [`archive/2026-11-29_unverified_account_hint_notice.md`](archive/2026-11-29_unverified_account_hint_notice.md) |
| Public-ID lookup lifecycle hardened | 2026-11-29 | [`archive/2026-11-29_peer_lookup_lifecycle.md`](archive/2026-11-29_peer_lookup_lifecycle.md) |
| Gate-cleanup const regression fixed | 2026-11-29 | [`archive/2026-11-29_gate_const_regression.md`](archive/2026-11-29_gate_const_regression.md) |
| Dependency features tightened; docs corrected | 2026-11-29 | [`archive/2026-11-29_dependency_feature_audit.md`](archive/2026-11-29_dependency_feature_audit.md) |
| Home share refreshes keep the newest read | 2026-11-29 | [`archive/2026-11-29_share_refresh_sequence.md`](archive/2026-11-29_share_refresh_sequence.md) |
| Broadcast history reloads keep live rows | 2026-11-29 | [`archive/2026-11-29_broadcast_history_reload.md`](archive/2026-11-29_broadcast_history_reload.md) |
| Broadcast sends share one in-flight guard | 2026-11-29 | [`archive/2026-11-29_broadcast_send_guard.md`](archive/2026-11-29_broadcast_send_guard.md) |
| Stored attachment lookup consolidated in Rust | 2026-11-29 | [`archive/2026-11-29_canonical_attachment_lookup.md`](archive/2026-11-29_canonical_attachment_lookup.md) |
| Test-only `dm_outbox::count` removed | 2026-11-29 | [`archive/2026-11-29_removed_test_only_outbox_count.md`](archive/2026-11-29_removed_test_only_outbox_count.md) |
| Rust-owned friend-request consent line | 2026-11-29 | [`archive/2026-11-29_rust_owned_friend_request_consent.md`](archive/2026-11-29_rust_owned_friend_request_consent.md) |
| Test-only `seal_for_peer` wrapper removed | 2026-11-29 | [`archive/2026-11-29_removed_seal_for_peer.md`](archive/2026-11-29_removed_seal_for_peer.md) |
| TUI nickname editors prefill the current value | 2026-11-29 | [`archive/2026-11-29_tui_nickname_prefill.md`](archive/2026-11-29_tui_nickname_prefill.md) |
| Flutter Peer Info follows live ping quality | 2026-11-29 | [`archive/2026-11-29_flutter_peer_info_live_quality.md`](archive/2026-11-29_flutter_peer_info_live_quality.md) |
| Closing a TUI chat drops its transient state | 2026-11-29 | [`archive/2026-11-29_tui_close_transient_state.md`](archive/2026-11-29_tui_close_transient_state.md) |
| Always-true TUI runtime status removed | 2026-11-29 | [`archive/2026-11-29_runtime_status_removed.md`](archive/2026-11-29_runtime_status_removed.md) |
| Mobile test locks recover from poisoning | 2026-11-29 | [`archive/2026-11-29_test_lock_poison_recovery.md`](archive/2026-11-29_test_lock_poison_recovery.md) |
| Small Rust dead-code cleanup | 2026-11-29 | [`archive/2026-11-29_rust_small_dead_code.md`](archive/2026-11-29_rust_small_dead_code.md) |
| Open DM routes follow live Home peer rows | 2026-11-29 | [`archive/2026-11-29_flutter_dm_live_rows.md`](archive/2026-11-29_flutter_dm_live_rows.md) |
| Dead peer-sort helpers removed | 2026-11-29 | [`archive/2026-11-29_dead_peer_sort_helpers.md`](archive/2026-11-29_dead_peer_sort_helpers.md) |
| Flutter publishes cached share snapshots | 2026-11-29 | [`archive/2026-11-29_flutter_share_snapshot_publish.md`](archive/2026-11-29_flutter_share_snapshot_publish.md) |
| Unused location facade methods removed | 2026-11-28 | [`archive/2026-11-28_dead_location_facade_methods.md`](archive/2026-11-28_dead_location_facade_methods.md) |
| Uncalled FRB surfaces removed | 2026-11-28 | [`archive/2026-11-28_dead_frb_surfaces.md`](archive/2026-11-28_dead_frb_surfaces.md) |
| Web parameter DTOs extracted from the dispatcher | 2026-11-28 | [`archive/2026-11-28_web_param_dtos.md`](archive/2026-11-28_web_param_dtos.md) |
| Shared Web Audio binding for the beep and call adapters | 2026-11-28 | [`archive/2026-11-28_shared_web_audio_bindings.md`](archive/2026-11-28_shared_web_audio_bindings.md) |
| TUI in-app help matches the real bindings | 2026-11-28 | [`archive/2026-11-28_tui_help_accuracy.md`](archive/2026-11-28_tui_help_accuracy.md) |
| Flutter message-body taps open Peer Info | 2026-11-28 | [`archive/2026-11-28_flutter_message_body_taps.md`](archive/2026-11-28_flutter_message_body_taps.md) |
| Owner-side contact nicknames | 2026-11-28 | [`archive/2026-11-28_owner_side_contact_nicknames.md`](archive/2026-11-28_owner_side_contact_nicknames.md) |
| Flutter/web share deletion | 2026-11-27 | [`archive/2026-11-27_flutter_web_share_deletion.md`](archive/2026-11-27_flutter_web_share_deletion.md) |
| TUI local share deletion | 2026-11-27 | [`archive/2026-11-27_tui_local_share_deletion.md`](archive/2026-11-27_tui_local_share_deletion.md) |
| Native Flutter share folder UI | 2026-11-28 | [`archive/2026-11-28_native_share_folder_ui.md`](archive/2026-11-28_native_share_folder_ui.md) |
| Shared message DTO timestamps in Rust | 2026-11-28 | [`archive/2026-11-28_shared_message_timestamps.md`](archive/2026-11-28_shared_message_timestamps.md) |
| TUI share-action module extraction | 2026-11-28 | [`archive/2026-11-28_tui_share_action_extraction.md`](archive/2026-11-28_tui_share_action_extraction.md) |
| Inline `mobile_node`/web test extraction | 2026-11-28 | [`archive/2026-11-28_inline_test_extraction.md`](archive/2026-11-28_inline_test_extraction.md) |
| FRB codegen reproducibility | 2026-11-28 | [`archive/2026-11-28_frb_codegen_reproducible.md`](archive/2026-11-28_frb_codegen_reproducible.md) |
| Dead FRB/web binding removal | 2026-11-28 | [`archive/2026-11-28_dead_frb_bindings_removed.md`](archive/2026-11-28_dead_frb_bindings_removed.md) |
| Canonical five-column sort comparator | 2026-11-27 | [`archive/2026-11-27_canonical_sort_comparator.md`](archive/2026-11-27_canonical_sort_comparator.md) |
| Exhaustive FRB↔web dispatch drift guard | 2026-11-27 | [`archive/2026-11-27_frb_web_drift_guard.md`](archive/2026-11-27_frb_web_drift_guard.md) |
| Untrusted share-owner claim hardening | 2026-11-27 | [`archive/2026-11-27_share_owner_claim_hardening.md`](archive/2026-11-27_share_owner_claim_hardening.md) |
| Share manifest revision/ACL hardening | 2026-11-27 | [`archive/2026-11-27_share_manifest_hardening.md`](archive/2026-11-27_share_manifest_hardening.md) |
| TUI share creation | 2026-11-27 | [`archive/2026-11-27_tui_share_creation.md`](archive/2026-11-27_tui_share_creation.md) |
| Notification focus lifecycle + connected-only share pickers | 2026-11-27 | [`archive/2026-11-27_notification_focus_lifecycle.md`](archive/2026-11-27_notification_focus_lifecycle.md) |
| Device-centric location sharing (US-055) | 2026-11-27 | [`archive/2026-11-27_device_location_sharing.md`](archive/2026-11-27_device_location_sharing.md) |
| Incoming attachment descriptors survive Flutter/web persistence | 2026-11-27 | [`archive/2026-11-27_incoming_attachment_descriptors.md`](archive/2026-11-27_incoming_attachment_descriptors.md) |
| Rust-owned share re-advertising | 2026-11-27 | [`archive/2026-11-27_rust_owned_share_readvertise.md`](archive/2026-11-27_rust_owned_share_readvertise.md) |
| TUI private-share grant editor | 2026-11-27 | [`archive/2026-11-27_tui_share_grant_editor.md`](archive/2026-11-27_tui_share_grant_editor.md) |
| Canonical notification focus keys | 2026-11-27 | [`archive/2026-11-27_notification_focus_key.md`](archive/2026-11-27_notification_focus_key.md) |
| TUI message cursor + row-targeted chat verbs | 2026-11-27 | [`archive/2026-11-27_tui_message_selection.md`](archive/2026-11-27_tui_message_selection.md) |
| Rust-owned seen timestamps in Flutter Contacts/Peer Info | 2026-11-27 | [`archive/2026-11-27_rust_owned_seen_timestamps.md`](archive/2026-11-27_rust_owned_seen_timestamps.md) |
| Rust-owned last-connection label in Flutter Settings | 2026-11-27 | [`archive/2026-11-27_last_connection_rust_label.md`](archive/2026-11-27_last_connection_rust_label.md) |
| Orphaned generated-model test files | 2026-11-27 | [`archive/2026-11-27_orphan_generated_model_tests.md`](archive/2026-11-27_orphan_generated_model_tests.md) |
| Shared integration-test DB helper | 2026-11-27 | [`archive/2026-11-27_shared_integration_db_helper.md`](archive/2026-11-27_shared_integration_db_helper.md) |
| Flutter network-details parity | 2026-11-27 | [`archive/2026-11-27_flutter_network_details_parity.md`](archive/2026-11-27_flutter_network_details_parity.md) |
| Display-parity details (e2e reload marker, DM reactions, Peer Info stats) | 2026-11-27 | [`archive/2026-11-27_display_parity_details.md`](archive/2026-11-27_display_parity_details.md) |
| TUI mouse ownership matches prompt/call/editor precedence | 2026-11-27 | [`archive/2026-11-27_tui_mouse_ownership.md`](archive/2026-11-27_tui_mouse_ownership.md) |
| TUI modal-editor boundary + renderer parity | 2026-11-27 | [`archive/2026-11-27_tui_modal_editor_boundary.md`](archive/2026-11-27_tui_modal_editor_boundary.md) |
| Key-driven TUI sessions + input/reply-preview fixes | 2026-11-27 | [`archive/2026-11-27_tui_key_driven_sessions.md`](archive/2026-11-27_tui_key_driven_sessions.md) |
| TUI focus finalization, one-level `Esc` + wheel selection | 2026-11-27 | [`archive/2026-11-27_tui_focus_and_wheel_routing.md`](archive/2026-11-27_tui_focus_and_wheel_routing.md) |
| `url` 2.5.9 + `form_urlencoded` 1.2.3 (RUSTSEC-2026-0592) | 2026-11-27 | `deps: take url 2.5.9` |
| Reply snapshots canonicalized at every trust boundary | 2026-11-27 | [`archive/2026-11-27_reply_ref_boundary_canonicalization.md`](archive/2026-11-27_reply_ref_boundary_canonicalization.md) |
| Group names validated at the Rust choke point | 2026-11-27 | [`archive/2026-11-27_group_name_validation.md`](archive/2026-11-27_group_name_validation.md) |
| Rust-owned quick-reaction palette in both frontends | 2026-11-27 | [`archive/2026-11-27_quick_reaction_palette_parity.md`](archive/2026-11-27_quick_reaction_palette_parity.md) |
| Settings "Network size" follows live connected peers | 2026-11-27 | [`archive/2026-11-27_network_size_display_parity.md`](archive/2026-11-27_network_size_display_parity.md) |
| Flutter Settings peer-row ordering matches the TUI | 2026-11-27 | [`archive/2026-11-27_flutter_settings_peer_order.md`](archive/2026-11-27_flutter_settings_peer_order.md) |
| Settings peer rows open Peer Info + Settings `Ctrl+P` | 2026-11-26 | [`archive/2026-11-26_tui_settings_peer_rows.md`](archive/2026-11-26_tui_settings_peer_rows.md) |
| TUI manifest-deletion publishing | 2026-11-27 | [`archive/2026-11-27_tui_share_deletion_publishing.md`](archive/2026-11-27_tui_share_deletion_publishing.md) |
| Read-only TUI Shares tab + visible share events | 2026-11-26 | [`archive/2026-11-26_tui_readonly_shares_tab.md`](archive/2026-11-26_tui_readonly_shares_tab.md) |
| Flutter/web manifest-deletion publishing | 2026-11-26 | [`archive/2026-11-26_flutter_share_publish.md`](archive/2026-11-26_flutter_share_publish.md) |
| Flutter/web peer-share discovery + explicit acceptance | 2026-11-26 | [`archive/2026-11-26_flutter_share_discovery.md`](archive/2026-11-26_flutter_share_discovery.md) |
| Flutter/web share manifest refresh + re-advertise | 2026-11-26 | [`archive/2026-11-26_flutter_share_network_actions.md`](archive/2026-11-26_flutter_share_network_actions.md) |
| Flutter/web private-share grant editor | 2026-11-24 | [`archive/2026-11-24_flutter_share_grant_editor.md`](archive/2026-11-24_flutter_share_grant_editor.md) |
| Read-only Flutter/web share list + detail | 2026-11-24 | [`archive/2026-11-24_flutter_readonly_shares_ui.md`](archive/2026-11-24_flutter_readonly_shares_ui.md) |
| Two-node share blob pull → folder apply test | 2026-11-24 | [`archive/2026-11-24_two_node_share_blob_pull.md`](archive/2026-11-24_two_node_share_blob_pull.md) |
| Share offers stop leaking the local unknown-owner marker | 2026-11-24 | [`archive/2026-11-24_share_offer_owner_marker.md`](archive/2026-11-24_share_offer_owner_marker.md) |
| Shared DB-backed broadcast unread watermark | 2026-11-23 | [`archive/2026-11-23_broadcast_unread_watermark.md`](archive/2026-11-23_broadcast_unread_watermark.md) |
| TUI DM/group unread banners + scroll fidelity | 2026-11-23 | [`archive/2026-11-23_tui_dm_group_unread.md`](archive/2026-11-23_tui_dm_group_unread.md) |
| TUI Log "Copy All" parity (`Ctrl+C`, OSC 52) | 2026-11-23 | [`archive/2026-11-23_tui_log_copy_all.md`](archive/2026-11-23_tui_log_copy_all.md) |
| TUI clipboard parity (`Ctrl+C`, OSC 52) | 2026-11-23 | [`archive/2026-11-23_tui_clipboard.md`](archive/2026-11-23_tui_clipboard.md) |
| Notification sounds + desktop alerts (US-027/US-028) | 2026-11-21 | [`archive/2026-11-21_notifications.md`](archive/2026-11-21_notifications.md) |
| LAN-only mode toggle (US-051) | 2026-11-21 | [`archive/2026-11-21_lan_only_mode.md`](archive/2026-11-21_lan_only_mode.md) |
| Public bootstrap nodes / internet discovery (US-050) | 2026-11-12 | [`archive/2026-11-12_public_bootstrap_discovery.md`](archive/2026-11-12_public_bootstrap_discovery.md) |
| Sibling-device claim authority (P0 identity) | 2026-11-02 | [`archive/2026-11-02_sibling_device_claims.md`](archive/2026-11-02_sibling_device_claims.md) |
| Message reactions (US-008) | 2026-11-21 | [`archive/2026-11-21_message_reactions.md`](archive/2026-11-21_message_reactions.md) |
| DM typing indicators (US-009) | 2026-11-21 | [`archive/2026-11-21_typing_indicators.md`](archive/2026-11-21_typing_indicators.md) |
| Local sent-message edits (US-005, edit half) | 2026-11-20 | [`archive/2026-11-20_local_message_edits.md`](archive/2026-11-20_local_message_edits.md) |
| Store-and-forward DM outbox (sealed envelopes, retry on reconnect, dedup, expiry) | 2026-11-19 | [`archive/2026-11-19_store_and_forward_dm_outbox.md`](archive/2026-11-19_store_and_forward_dm_outbox.md) |
| Reply / quote to a specific message (US-006) | 2026-11-18 | [`archive/2026-11-18_reply_quote.md`](archive/2026-11-18_reply_quote.md) |
| Keyboard shortcut help overlay (US-029) + Flutter help dialog | 2026-11-17 | [`archive/2026-11-17_keyboard_shortcuts_help.md`](archive/2026-11-17_keyboard_shortcuts_help.md) |
| Clear the remaining audit advisories (diesel 2.4.0, libsqlite3-sys 0.39.1, gossipsub, quinn-proto) | 2026-11-17 | `227f214` |
| CI checks report the checked command's exit code (no `tee` false PASS) | 2026-11-17 | `1835967` |
| Peer blocklist / mute (US-054) | 2026-11-12 | [`archive/2026-11-12_peer_blocklist.md`](archive/2026-11-12_peer_blocklist.md) |
| Manual peer address entry (US-053) | 2026-11-02 | `efa5e46` |
| Connection quality indicators (US-052) | 2026-11-08 | [`archive/2026-11-08_connection_quality.md`](archive/2026-11-08_connection_quality.md) |
| `clap` 4.6.10 + `sha2` 0.11.2 (compatible patches, no source change) | 2026-11-27 | `deps: take clap 4.6.10 and sha2 0.11.2` |
| `sha2` 0.10 → 0.11.1 (attachment `file_id` digest, no source change) | 2026-11-01 | `deps: take sha2 0.11` |
| `tower-http` 0.6 → 0.7 (web server static files + CORS) | 2026-10-31 | `deps: take tower-http 0.7` |
| `libp2p` 0.57.0 → 0.57.1 (deliberate pin bump) | 2026-10-30 | `deps: move the libp2p pin to 0.57.1` |
| `libsqlite3-sys` 0.36 → 0.38 via diesel 2.3.14; `ctutils`/`tokio` advisory bumps | 2026-10-29 | `deps: take libsqlite3-sys 0.38 and clear two advisories` |
| Human-readable attachment sizes (`2 KiB`, `64 MiB`) | 2026-10-26 | [`archive/2026-10-26_attachment_size_labels.md`](archive/2026-10-26_attachment_size_labels.md) |
| Live-reference accuracy pass (identity, architecture, files, web, README) | 2026-10-26 | `docs: correct the live references against the code` |
| Documentation restructure: archive, live docs, one backlog, link checker | 2026-10-21 | `ce28979` … `604ff0c` |
| Contacts search in both frontends | 2026-10-21 | [`archive/2026-10-21_contacts_search.md`](archive/2026-10-21_contacts_search.md) |
| Peer Info stats rows | 2026-10-20 | [`archive/2026-10-20_peerinfo_stats_rows.md`](archive/2026-10-20_peerinfo_stats_rows.md) |
| Per-message latency in Flutter + web | 2026-10-20 | [`archive/2026-10-20_message_latency_parity.md`](archive/2026-10-20_message_latency_parity.md) |
| Log-event parity (`file_received` / `peer_expired`) | 2026-10-20 | [`archive/2026-10-20_log_event_parity.md`](archive/2026-10-20_log_event_parity.md) |
| Delivery-receipt ticks in Flutter + web | 2026-10-20 | [`archive/2026-10-20_delivery_receipts_parity.md`](archive/2026-10-20_delivery_receipts_parity.md) |
| File attachments over chat | 2026-10-04 | [`files_attachments.md`](files_attachments.md) |
| Web frontend (Flutter Web + Rust node server) | 2026-10-18 | [`web_frontend.md`](web_frontend.md) |
| Identity, device binding, contacts, calls signaling | 2026-09-21..09-26 | [`identity.md`](identity.md) |
| rustls 0.23.46 / rustls-webpki 0.103.16 (5 advisories cleared) | 2026-10-21 | `3e5beba` |
| `scripts/build-all.sh` (TUI + web in one command) | 2026-10-21 | `523790e` |
