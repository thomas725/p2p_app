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

### Shipped P1 items moved to archive

- Flutter Linux desktop app (package + notifications + tray) — **done** (desktop-session tray click still manual). Record: [`archive/2026-12-12_backlog_cleanup_done_items.md`](archive/2026-12-12_backlog_cleanup_done_items.md).
- Call media transport — **transport + browser/Android/Linux desktop/TUI adapters shipped; iOS/macOS/Windows waived**. Record: [`archive/2026-12-12_backlog_cleanup_done_items.md`](archive/2026-12-12_backlog_cleanup_done_items.md) and [`archive/2026-11-22_call_media_transport.md`](archive/2026-11-22_call_media_transport.md).

### Everything-app gap analysis (2027-01-01)

Audited against the "serverless everything-app" goal (Android + Linux desktop +
Linux terminal, no central servers). What already ships is broad: messaging
(broadcast/DM/group with replies, edits, reactions, typing, ticks, unread,
attachments), sealed-DM E2E + a store-and-forward outbox, content-addressed
attachments, versioned file shares / folder sync, device-centric location
sharing, voice calls with working audio adapters on Linux/Android/web/TUI,
accounts with device binding + signed claims, discovery (mDNS, public DHT,
direct invites, relay/DCUtR/AutoNAT), opt-in at-rest encryption, blocklist,
and a web display client. The gaps below are ranked by how much they block
the "everything-app" claim; all policy/formatting stays in Rust per the
house rules.

- [ ] **Own-device message sync** — devices of one account are separate peers
  with no history sync (see the known-limitations table). The sealed DM lane
  and sibling-device claim authority already exist; account-level history sync
  could ride them. Biggest everyday gap for a multi-device user.
- [ ] **Message retraction ("delete for everyone")** — local delete is a
  tombstone only (by design). Add a wire-level retract: DM lane for DMs,
  signed gossipsub payload for group/broadcast; recipient marks the row hidden
  with a `retracted` marker on every reload path, both frontends.
- [ ] **Offline delivery via guardian peers (the serverless answer to
  battery-powered, intermittently-online mobiles)** — today only the
  *sender's* device holds undelivered traffic (the sealed-DM outbox, 7-day
  expiry). A phone that is asleep/offline past that window silently loses its
  DMs, and nothing at all holds group traffic or share updates for an offline
  peer. Verified absent: no mailbox/guardian/proxy mechanism exists anywhere
  in the codebase. Design direction, reusing what already ships:
  (a) **own devices are automatic guardians** — devices bound to the same
  account (device-binding + signed sibling claims already exist) hold sealed
  envelopes for each other and push them on reconnect; recipient-side dedup
  (`messages::incoming_dm_exists`) already makes redelivery safe;
  (b) **friend devices as opt-in proxies** — a friend explicitly grants
  "use my device as a mailbox" (per-friend consent + storage quota/eviction
  policy; the verified-user ACL pattern from shares and the blocklist gates
  apply), so an always-on desktop can relay for a friend's sleeping phone;
  (c) the wire lane reuses the sealed DM envelope — guardians store
  US-042-sealed bytes only, so they can never read message bodies; they do
  see sender/recipient ids and timing (metadata note for the consent copy);
  (d) extend later to group backfill-via-guardian and share blob hosting.
  Near-term prerequisite regardless of (a)/(b): surface an explicit
  "expired undelivered" state on the message row itself (the prune is now
  logged at info level; see this commit) instead of the row keeping its
  sent-but-never-delivered look.
- [ ] **Group/broadcast E2E encryption** — gossipsub payloads are plaintext
  (multi-recipient, by design). Sender-keys or an MLS-style group-key scheme;
  research first, this is the largest protocol item.
- [ ] **Voice notes** — the files lane already stores arbitrary blobs and the
  call-audio capture adapters exist on every supported target; a recorded
  voice-note attachment (`[voice] {duration}` chip, Rust-owned formatting) is
  mostly UI + capture glue.
- [ ] **Channels (multiple broadcast topics)** — broadcast is a single global
  topic (`CHAT_TOPIC = "test-net"`). Everything-app wants joinable named
  channels; includes picking a proper topic name before wider release and
  migrating the `messages.topic` column so old history stays visible.

## Records (shipped; details in archive/)

### File shares / folder sync UI — **shipped**

Shipped across Rust core, FRB/web, TUI and Flutter/web: private/public shares with verified-user ACLs, versioned manifests, snapshots/bound-folder apply, discovery/offer/manifest/publish flows, deletion publishing, native folder bind/snapshot/add-file, symlink-override add, and two-node blob-pull coverage. Web remains a display client (no server-local paths). Per-feature records live in [archive/](archive/) (`2026-11-24_*` through `2026-12-04_*` share entries); no open share UI work remains.

### Public bootstrap nodes (US-050) — **shipped**

All stages (Kademlia + Identify, NAT traversal, network details view, public
IPFS DHT) and all three follow-ups (config surface, relay reservation
triggering, AutoNAT-driven addressing) have shipped. The full record is in
[`archive/2026-11-12_public_bootstrap_discovery.md`](archive/2026-11-12_public_bootstrap_discovery.md);
the manual one-off dial (US-053) and the network-peer config surface have their
own archive entries.

---

## P2 — polish

From the 2027-01-01 gap analysis above (context there):

- [ ] **Read receipts (opt-in)** — receipt plumbing already exists
  (kinds 0/1); add a "seen" kind with a privacy toggle in Settings.
- [ ] **Group delivery indicators** — group rows hardcode
  `ChatMessage.confirmed = false`; per-member acks would need a group ack
  payload on the group topic.
- [ ] **Resume interrupted attachment pulls** — `.part` partials are GC'd at
  the next restart instead of resumed from the last chunk.
- [ ] **Chat transcript export** (text/JSON) beyond the location GPX export —
  Rust-owned formatter, both frontends.
- [ ] **Image thumbnails in Flutter chat bubbles** (TUI stays chip-only).
- [ ] **Swarm e2e flake under full-suite parallel load** —
  `test_spawn_handler_dm_store_and_forward_on_reconnect` times out on its 60 s
  delivery wait when all 21 swarm tests run in parallel on a many-core box
  (passes in isolation, twice verified 2027-01-01). The handler log shows
  `Failed to record DM retry attempt: failed to read DM attempt count` —
  SQLite contention is the likely cause: `build_test_swarm_with_db_identity`
  resolves the *default* DB (a shared `sqlite_1.db` in the repo root, which
  also leaves a stray `sqlite_1.db.key` sidecar behind after runs) instead of
  a per-test temp DB. Candidate fix: isolated DBs for the swarm e2e lane or
  `serial_test` serialization of the spawn-handler tests.

- [ ] **Rename `peer_id` to `device_id` across code/protocol/storage**: UI labels now say "Device ID" (peer id = per-install/device libp2p identity; user id = account). Rename the internal name everywhere later (Rust fields, DB columns/migrations, wire payloads, FRB/web, TUI/Flutter code, docs) to avoid coder confusion. Big compatibility touch — plan carefully.

### External messenger interoperability (WhatsApp/Signal/Telegram/Tox) — **research + Tox spike**

Research doc: [`interop_whatsapp_signal_telegram.md`](interop_whatsapp_signal_telegram.md).
WhatsApp official interop is EU DMA partner-gated; Signal has no open interop path
(bridge-only, with E2EE/ToS caveats); Telegram Bot API is lowest-risk first adapter.

Tox/Trifa spike (2026-12-23, feature `tox`, off by default): Zoxcore c-toxcore fork
pinned (`vendor/c-toxcore`, build `scripts/build-toxcore.sh`), interop boundary/store/API,
savedata, public DHT bootstrap (proven), 1:1 text + tracked msgv3 ACK/resend + DATA/FTV2-framed
round trips (tests), background service + node lifecycle hook, `tox_trifa_smoke` bin.
Two independent smoke processes exchanged tracked msgv3+ACK over public DHT. **Not proven:**
exchange with an actual Trifa/Trifa Material client (manual, needs Trifa peer), A/V, NGC,
Android/UI packaging, full Trifa wire compat. Next: run smoke against real Trifa peer;
then A/V or NGC slice.

### Dependency bumps — nothing urgent right now

`cargo audit` exits 0 with three unfixable allowed warnings (`chrono`, `paste`,
`yoke-derive`). The 2026-11-17 round cleared the earlier security advisories:
diesel 2.4.0 widened the SQLite range so `libsqlite3-sys 0.39.1` could land,
alongside `libp2p-gossipsub 0.50.1` and `quinn-proto 0.11.19`. The 2026-11-27
round took the transitive `url 2.5.8 → 2.5.9` patch for RUSTSEC-2026-0592.
The same day's compatibility sweep took the remaining compatible patches,
`clap 4.6.9 → 4.6.10` and `sha2 0.11.1 → 0.11.2`.

`cargo outdated --depth 1 --exclude libsqlite3-sys` runs clean (plain
`--depth 1` fails in the temp probe: diesel 2.4.1 caps libsqlite3-sys
<0.41). 2026-12-20: six semver-compatible lockfile bumps applied
(chrono/getrandom/serde/tokio/tracing/tracing-subscriber); remaining
direct rows are deliberate pins or semver-incompatible majors (see
[`dependencies.md`](dependencies.md)). Re-run before assuming this lane
is empty.

Details: [`dependencies.md`](dependencies.md).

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
| A DM to a peer offline >7 days is dropped | The sender-side outbox expires after 7 days; the prune is logged (info) but the local message row keeps looking sent. Tracked in the gap analysis above (mailbox/guardian peers). |
| The web frontend's HTTP Basic credentials are not encrypted on the wire | The server has no TLS of its own (it is a LAN display client). Put a TLS-terminating reverse proxy in front for any exposure beyond a trusted LAN; the browser-native credential dialog and the session cookie already keep the secret out of URLs, history and logs. |
| At-rest DB encryption (full) | Steps 1-6 shipped (key management, SQLCipher wiring, migration, TUI toggle, Flutter web selector, passphrase startup wiring, OS keychain wiring) but the feature stays opt-in. Enabling by default is a product decision; OS keychain mode depends on platform keychain availability. Identity-derived and passphrase modes work today. See the P1 item. |
| `cargo outdated` probe currently errors | `cargo outdated --depth 1` currently fails with a `libsqlite3-sys` links conflict in the temp probe (observed 2026-12-14), so row count is unknown; last known rows were informational only. See the dependency lane above. |
| Calls have no device audio on iOS / macOS / Windows | The media transport ships (μ-law frames over the calls lane); Flutter web, Android and Linux desktop (PipeWire `pw-record`/`pw-play`) have real mic/speaker adapters, and the TUI has an opt-in `cpal` adapter (`tui-audio`). iOS/macOS/Windows native Flutter targets still have transport only (see US-044 above). |
| Native Flutter desktop builds have only best-effort Linux notifications | The primary desktop path is the browser frontend, which delivers both channels through the WebAudio/`Notification` adapters. Android uses the MethodChannel. The Flutter Linux desktop build now attempts system notifications via `notify-send` and sound via `canberra-gtk-play`/PipeWire sound files (best effort, no permission prompt); other native desktop targets still have no notification adapter. TUI users get bell/OSC 777. Linux desktop packaging/tray integration is tracked in P1. |

---

## Closed recently

| Item | When | Where |
|---|---|---|
| Message-history search (conversation-scoped, Rust-owned; TUI `Ctrl+F` overlay + jump, Flutter dialogs + tap-to-jump) | 2027-01-01 | [`archive/2027-01-01_message_history_search.md`](archive/2027-01-01_message_history_search.md) |
| Web `shortIdTail` routed in top-level dispatch; wrong expectation fixed + value regression test | 2026-12-11 | `ae537a14`, `415568fa` |
| TUI share shortcut-help test aligned with real `R rename` binding | 2026-12-11 | `3528b68a` |
| Flutter settings widget-test unused import removed (`flutter analyze` clean) | 2026-12-11 | `e1cb6d0a` |
| Settings sort helpers moved to Rust (peer IDs + bound devices) | 2026-12-09 | `f9a15255` |
| Contact-match filter moved to Rust | 2026-12-09 | `7e19c7da` |
| Flutter sync helpers made exception-safe with Dart fallback | 2026-12-09 | `30522c8f`, `8ccd69cd` |
| TUI group peer-id slot restore on queue failure | 2026-12-09 | `23aee337` |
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
| DHT peer/bootstrap persistence across restarts | 2026-12-14 | `c95fd126` |
| NAT traversal / reachability (AutoNAT, relay-v2/DCUtR, UPnP/NAT-PMP/PCP) | 2026-12-20 | `a4cbc4b4` + follow-up commits (see this section in git history) |
| DHT mode 3-state + hide dead announcement UI | 2026-12-14 | [`archive/2026-12-14_dht_mode_ui_cleanup.md`](archive/2026-12-14_dht_mode_ui_cleanup.md) |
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
