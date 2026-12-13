# Identity, device binding, contacts, and calls

Lane: **backlog §11** in [`archive/2026-09-02_backlog.md`](archive/2026-09-02_backlog.md)
(user/device identity + contact list first + calls later).

## Scope & status

**Shipped.** This document is the design of the identity layer and the record
of why it looks the way it does. The implementation landed across
2026-09-21 → 2026-09-26; the "design" sections below are kept as the
rationale, and the code is the authority for current behaviour.

What shipped:

| Piece | Where |
|---|---|
| Account key + `users` rows | `src/identity.rs` (`provision_my_user`, `store_account_key`, `get_stored_account_key`) |
| Signed device-binding claims | `src/identity.rs` (`mint_device_binding`, `sign_device_binding_claim`, `verify_device_binding_claim`, `save_device_binding`) |
| Contact roster | `src/contacts.rs` |
| Device-binding protocol | `src/behavior.rs` (`/p2p-chat/device-binding/1.0.0`), `src/swarm_handler.rs` |
| Calls | `src/calls.rs` (`CallSession`, `CallState`) + `src/call_media.rs` (μ-law frames, jitter buffer) |
| Frontends | TUI Contacts tab, Flutter ContactList, and the web mirror of both |

An already-bound *sibling* device of the same user may add another device to
that user's set, in addition to the account key. This decision and its hostile-
device invariant are recorded in
[`archive/2026-11-02_sibling_device_claims.md`](archive/2026-11-02_sibling_device_claims.md).

## The pre-implementation state (historical)

The section below describes the repo **before** this lane landed. It is kept
because the design was anchored to it.

- **One keypair per install**: `src/db.rs` load-or-generates a single libp2p identity keypair;
  a fresh install → a fresh keypair. Stored in the `identities` table (`key` → Binary, Ed25519,
  with `last_tcp_port`/`last_quic_port`/`self_nickname`).
- **No user concept existed**: every message/recipient/session/group row keyed on `peer_id`
  (the device). A "user" was implicitly one device; multi-device-per-user, contacts, and
  calls had **no schema, no binding, no FRB surface**.
- `peer_id` **is** identity: DMs address a peer_id, groups are peer-membered. Nothing changes in
  how the mesh transports/keys work; the identity layer sits *above* the transport.

## The two-layer identity graph

### Layer 1 — account identity (the user, root of trust)

A **user** is a stable account pubkey. `user_id` is a self-verifying, centrally-registry-free
fingerprint (multihash of the account pubkey), so a user can be referred to by key alone with no
lookup service.

- The account key is the **only** signer that can bind devices into that user's device-set.
- A per-install keypair holds only its own libp2p key — **not** the account key — so any device
  can mint claims **only inside the user identity it was provisioned under**, and can never mint
  a binding for a **foreign** user's set. This is the §11.1 hostile-device invariant, enforced
  cryptographically (absent the foreign account key, a forged claim fails verification at any
  receiver).

### Display names

Frontends resolve peer labels through Rust-owned nickname/display helpers.
Known peers prefer a local nickname, then a received nickname, then a
generated petname, rendered with a short peer-id suffix. Unknown peers that
were never stored as contacts are not persisted by display-name resolution and
fall back to the short peer-id tail. The shared API/web method
`peerDisplayNameOrShort` exposes this rule to Flutter/web; the TUI uses the
same Rust helper directly.

If an unknown peer later becomes a known contact, later resolution must not be
stuck on the old short-id fallback (regression-covered by integration tests).

### Device-binding prompt

An incoming `device_binding_intro` is shown as an explicit prompt in both
frontends (never auto-accepted). The prompt shows the peer's resolved display
name (same Rust rule as other peer labels) and offers Allow/Accept or
Decline/Cancel. While a prompt is active, additional intros are dropped
(single-slot) to avoid stacked/conflicting decisions.

When a device is bound into a user (`device_binding_received`), both frontends
show the Rust-owned confirmation notice from
`fmt::device_binding_received_notice` (TUI popup, Flutter/web SnackBar).

### Friend requests

Incoming friend requests are surfaced as an explicit user decision (never
auto-accepted). Rust delivers the verified request with a Rust-built notice; the
TUI enqueues a prompt and the Flutter/web UI shows a dialog. Accept/Decline is
sent back for the specific request id, and the resolved event carries the
Rust-owned outcome notice shown by both frontends.

### Layer 2 — device binding (the device)

Each install keeps its existing per-install libp2p keypair and `peer_id`. What's added is a
*signed binding* of that peer_id into exactly one user's device-set:

```
claim = sign_{account}(user_id ‖ device_pubkey ‖ claim_id)
```

The original sketch also signed `bound_at`; the shipped layout does not (see
*Provisioning + claims exchange* below for the rationale).

- Rule: a device row is **only** trusted when its claim verifies against the claimed
  user's account pubkey. Any peer verifies before trusting the binding.
- One row per `(user_id, peer_id)`; revocation flips `revoked_at` (the account key re-signs).

### New crate surface

| Surface | Purpose |
|---|---|
| `users` — `user_id`, `account_pubkey`, `created_at`, `self_nickname` | the account/identity rows |
| `device_bindings` — `claim_id`, `user_id`, `peer_id`, `device_pubkey`, `claim` (sig bytes), `bound_at`, `revoked_at` (null = live) | the signed device-set |
| `contacts` — `owner_user_id`, `contact_user_id`, `nickname_override`, `added_at`, `last_seen` | the contact list (users, not peers) |
| `identities` (existing) | unchanged — still the per-install keypair |

Messages/receipts/sessions/groups stay peer/group-keyed; only the *app-layer addressing* grows a
user→device resolution. No DB migration touches the message lanes.

## FRB / bindings (one committed block)

New canonical fn per concept (following the item-9/10 single-binding rule — one Rust fn, one
binding, Dart calls it, no Dart reimplementation, no `hide` clauses):

- `api::get_my_user_id` — this install's user (resolves `identities` + its binding).
- `api::get_user_devices(user_id)` — bounded (recent-N) device-set.
- `api::send_device_binding_intro(peer_id)` / `api::accept_device_binding(peer_id, device_pubkey)` —
  the two frontends' device-binding actions; verification and minting stay inside Rust.
- `api::get_contacts_with_stats` — the contact roster with per-device stats (single round trip).
- `validate_nickname` / `network_size_label` stay as the existing single bindings (not re-touched).

Provisioning, claim verification, and direct contact-row edits are **Rust-internal**
(`identity::{provision_my_user, verify_device_binding_claim, add_contact, remove_contact}`):
startup auto-provisions, the swarm verifies claims at the receive choke point, and the current
frontends only read the roster. They are deliberately not FRB/web bindings.

Requires the FRB regeneration protocol from AGENTS.md (codegen `=2.13.0` → re-append clippy
allows → `cargo fmt --all` → delete untracked `.h` → `cargo ct` + `cargo test --all-features` +
`flutter analyze`/`flutter test`). The whole bindings change lands as **one** commit.

## Transport lanes (design sketch — both lanes have since shipped)

The bullets below record the design-time intent; each was superseded by an
implementation slice documented further down.

- **Claims** travel their own `request_response` lane (not the DM lane) — receiver stores only
  after signature-verification succeeds.
- **Backfill** (store-and-forward for offline members) shipped 2026-09-26 as anonymous
  gossipsub traffic on a derived `group:<group_id>:backfill` topic; the watermark is recomputed
  per request (no row). See *Group-message backfill* below and §11.5 of the archived backlog.
- **Calls/videocalls** ship un-gated: signaling on `/p2p-chat/call/1.0.0` and
  G.711 μ-law media frames on `/p2p-chat/call-media/1.0.0` (both `request_response`).
  The `calls` Cargo feature stays an **empty** placeholder for future media
  dependencies (device audio adapters/codecs) so default/mobile builds stay lean —
  the same device-binding precedent. Neither signaling nor transport is gated
  behind it. The transport slice is recorded in
  [`archive/2026-11-22_call_media_transport.md`](archive/2026-11-22_call_media_transport.md).

## Sequencing — contacts first, calls later

Design-time ordering, kept for the record; all three steps have since landed
(the dated slices below are the history).

1. **Identity layer**: `users` + `device_bindings` + signed-claim verification (the root-of-trust
   prerequisite). New bindings listed above (minus contacts).
2. **Contacts**: `contacts` table + `get_contacts_with_stats` + Dart surface (direct row edits
   stayed Rust-internal).
3. **Calls/videocalls** (later): signaling and μ-law transport both ship **un-gated**,
   with the empty `calls` feature kept for future device/audio deps. Uses the call vs.
   user identity; multi-device lanes follow §11.

## Contacts tab (replaces the Peers tab) — user decision (2026-09-24)

Recorded from the user directly (the "Dart surface" of step 2). Applies to **both** frontends
(TUI + Flutter) to keep the shared parity rules (single canonical model, one Rust fn per binding,
TUI/Flutter sort parity).

- **Replace the Peers tab with a Contacts tab.** The tab's rows become *contacts*: unbound peers
  still appear (as single-device rows, exactly today's behavior), and peers that resolve to a user
  via `device_bindings` are grouped under that user.
- **This install's own device is never a contact.** Provisioning self-binds our peer and keeps its
  `peers` row (the `device_bindings` foreign key needs it), so the roster loaders
  (`peers::load_peers` / `peers::load_known_peers`) filter the local peer ID out through
  `db::existing_local_peer_id` (a non-generating read: listing peers must not provision an
  identity), and the TUI's live `add_peer_to_state_list` skips it too. Without that filter a
  provisioned install listed *itself* as a contact — the row showed the account-level name
  (`untiring-taipan (xoa)`), while clicking it opened a DM titled with the device-level name of
  our own peer (`smart-lacewing (4io)`).
- **Single-device contact ≈ today's peer row.** Minimal behavior change; click/selection/message
  flows stay as they are (peer click → DM, message click → sender's PeerInfo).
- **Multi-device contact = one row.** A user with several bound devices shows a single contact row
  aggregating all of them (device count, and the device rows are reachable/expandable from the
  contact — exact expand behavior lands with the TUI/Flutter implementation).
- **Two-sided nicknames.** Devices *and* users may each carry a nickname from the owner's side
  (`peer_local_nickname` for a device, `contacts.nickname_override` for a user) and from the
  receiving user's side (`received_nickname`, `users.self_nickname`); the two may differ. The
  contact row's display name resolves: user `nickname_override` → user `self_nickname` → best
  device display name, keeping the existing `get_peer_display_name` precedence (local → received
  → petname) for the device level.
- **Owner-side contact nicknames are Rust-owned (2026-11-28).**
  `identity::set_contact_nickname(contact_user_id, nickname)` is the only writer for
  `contacts.nickname_override`: it derives the owner from the local device binding, refuses self
  or unknown users, validates with `nickname::validate_nickname`, and treats `None` as a clear.
  The shared FRB/web method is `setContactNickname`; the TUI binds it to `Ctrl+N` on the Contacts
  tab and Flutter exposes it only on `isUser` rows. Unbound/device rows keep the separate
  device-level nickname editor on Peer Info. Roster reloads re-read the override from SQLite, so
  the memoized device display-name cache needs no invalidation.
- **Nickname editors prefill their current value in both frontends.** Flutter's dialogs start from
  the displayed self/local nickname; the TUI's Settings editor starts from `own_nickname` and its
  Peer Info editor starts from the explicit `local_nicknames` entry only (never from the presented
  or own nickname). An unchanged local submit is a no-op, and both frontends keep the editor open
  with the canonical validation hint on bad input.

### Canonical backend shape (both frontends render against this)

A single Rust model + one bulk loading fn feeds both UIs (replacing the peer-list path):

- `ContactRow` = `contact_id` (user_id or peer_id), display name, `is_user`, device list,
  aggregated stats (dm_count, broadcast_sent_to_peer summed across the user's devices), aggregate
  `first_seen`/`last_seen` (min/max across the group), and the per-device rows.
- Grouping: reverse `device_bindings` lookup (`find_user_id_for_peer`) over `load_peers`; build a
  `HashMap<Option<user_id>, Vec<peer>>`. Bulk `get_all_peer_stats` provides counts (same two-pass
  query) which are summed per group.
- Sort parity: the TUI sort and the Flutter `sortContacts` binding keep the deterministic rules,
  now over contact rows (ties on the contact's stable key = the user_id, or peer_id for unbound
  rows).
- Display-name rule above lives in `nickname.rs` so both frontends agree; the existing
  `DISPLAY_NAME_CACHE` invalidation points stay the source of freshness.

## Explicit deferrals (recorded, not forgotten)

- ~~Backfill transport choice + watermark persistence location~~ — **resolved 2026-09-26**:
  anonymous gossipsub on the derived backfill topic, watermark recomputed per request.
- ~~Who may *add* a sibling device (device-signed vs. account-key-only)~~ — **resolved 2026-11-02**:
  an already-bound sibling device may sign a claim for a new device, as well as the account key.
  See [`archive/2026-11-02_sibling_device_claims.md`](archive/2026-11-02_sibling_device_claims.md).
- Same-user message sync across devices requires ≥1 of the user's devices online within the gap —
  no external store-and-forward (the §11 note; not a separate promised server lane).

## Provisioning + claims exchange (landed 2026-09-25) — resolved decisions

First implementation slice of the identity layer. Three decisions resolved (deviations from the
proposal above are bolded):

- **Claim message layout keeps `bound_at` out of the signed bytes.** Signed message =
  `user_id ‖ device_pubkey ‖ claim_id` (NOT `... ‖ claim_id ‖ bound_at` as the original sketch
  had it). Shared `identity::device_binding_claim_message` builds it byte-for-byte for both the
  verifier and the minters, so nothing can drift. `bound_at` is carried in the claim record for
  display/ordering only (it is mint-time, visible on the claim record itself).
- **`identities` gains a nullable `account_key BLOB`** (the table sketch above originally said
  "identities unchanged").
  Deviation: sibling-device claims can only be minted by the account holder; since the account key
  cannot be reconstructed from the account pubkey, the install that provisions must persist it. The
  swap of the per-install keypair to the account key stays **rejected** (that would collapse
  multi-device identity); account_key is a *retained* addition, seeded by
  the Rust-internal `identity::provision_my_user` (idempotent) — re-provisioning never changes the account root.
- **Mobile auto-provisions at node start** (`mobile_node::start_node_impl`): every install
  provisions a fresh user identity on first start (idempotent; later starts reuse the account).
  No "create account" UI is needed — the Contacts tab grouping just always applies. The Flutter
  app surfaces incoming `device_binding_intro` events as an explicit **Allow/Decline** dialog
  (`promptDeviceBinding`, `@visibleForTesting` accept seam like `SortContactsOverride`) whose
  Allow calls `acceptDeviceBinding`; `device_binding_received` refreshes the roster. The
  initiating direction (device advertises itself to a peer's account) is the per-device
  **link** action in the Contacts table (`onLinkDevice` → `sendDeviceBindingIntro`) — the
  "add my second device" flow: run it on the new device, targeting the account holder already
  in the roster.
- **Receivers never auto-mint on an intro.** An incoming `intro` is surfaced as an event only
  (`SwarmEvent::DeviceBindingIntro`, later `DeviceBindingReceived { user_id }` after the account
  holder calls `accept_device_binding`); the holder explicitly accepts. Claims (`kind: "claim"`)
  are verified and bound by `identity::receive_device_binding_claim` (called from
  `swarm_handler::verify_and_bind_claim`) only after the account-signed claim passes, enforcing
  the §11.1 hostile invariant. The account root is materialized insert-if-absent with no display
  data, and the claim's self-declared `self_username`/`self_nickname` are persisted **only after**
  verification succeeds — an unverified claim can never overwrite a known account's display seams.
- **Friend-request account proof (2026-11-29):** signed friend requests may carry
  the same account-signed device claim plus the account pubkey. This is verified
  without any local binding and, on explicit friend acceptance, materializes the
  account root and device binding before adding the owner-level contact. A bare
  claimed `user_id` still never authorizes the owner row; Rust's canonical notice
  labels only a checked proof as `verified account {user_id}`. See
  [`peer_discovery_by_id.md`](peer_discovery_by_id.md#identity-mapping).
- Transport: `device_binding` request/response behaviour (protocol id
  `/p2p-chat/device-binding/1.0.0`) minted/consumed by `identity::{intro,mint,verify}_device_binding*`
  and routed/managed in `swarm_handler`; sends are queued as `SwarmCommand::SendDeviceBinding` and
  issued through the existing `request_response` machinery (carries `Box<DeviceBindingRequest>`).
- **TUI parity for intros (landed with the mobile slice):** the TUI auto-provisions at startup
  (same idempotent `provision_my_user(None, None)` call as mobile) and surfaces
  `DeviceBindingIntro` as a **modal prompt** (single-slot `AppState.device_binding_prompt`,
  rendered as the window popup): `a` accepts — mints the signed claim via
  `identity::mint_device_binding` and queues `SwarmCommand::SendDeviceBinding` — and any other
  key (incl. `d`/Esc) declines. Explicit-accept only, mirroring the mobile Allow/Decline
  dialog; `DeviceBindingReceived` shows a confirmation popup. Tested in the bin input/render
  suites (bin 249).
- Verification gate: `cargo ct` clean, `cargo test --all-features` green (lib 299, bin 244,
  integration suites incl. new identity provisioning/mint/hostile-claim tests), `flutter analyze`
  clean, `flutter test` 18/18. Committed as its own slice.
- **Settings exposure of the account (added 2026-09-25, peer navigation 2026-11-26):** both
  frontends show the account's `user_id` and its bound devices (peer_id + bound-at) on the
  Settings tab. TUI renders `User ID: —` / `Bound devices: N` + `› {display} (bound {at})` rows via
  `identity::{my_user_id, my_user_devices}` (no FRB regen needed — `getMyUserId`/`getUserDevices`/
  `MobileDeviceInfo` were already in the generated Dart); Flutter shows User ID (`Not provisioned`
  when null) and a Bound-devices card whose rows open the device's PeerInfo. Both frontends now
  make connected-peer and bound-device rows clickable, ordered by peer ID; the TUI shares the
  exact visual rows between rendering and mouse hit-testing, and `Ctrl+P` targets the first
  connected peer else the first bound device. Identity refresh triggers are shared: at startup
  after auto-provision, after accepting an intro (mint), on
  `DeviceBindingReceived`, and (Flutter) on Settings-tab open. The TUI device-binding slice also
  fixed a latent bin-suite DB race: two click-handler tests called `handle_mouse_left_click`
  (which DB-reads via `resort_peers`/`load_dm_messages`) without `shared_db_test_lock()` — they
  now take it like every other DB test, and the two bare `.lock().unwrap()` sites use
  `PoisonError::into_inner`; the intermittent 3-test cascade no longer reproduces (30× click
  module, 5× full bin suite). Committed as its own slice.
- **Two-sided nickname propagation for the local user (2026-09-25, one file + call sites):** the
  edit-nickname path (`nickname::set_self_nickname`, which wires the Settings `(press 'n')` edit in
  the TUI and Flutter's `setSelfNickname`) now also updates the announced user-level name —
  `users.self_nickname` — for a provisioned install via `identity::set_my_user_nickname` (no-op,
  no error, when unprovisioned), so the name contacts resolve for our user rows (rule:
  `contacts.nickname_override` → `users.self_nickname` → best device) is no longer frozen at
  provision time. Both auto-provision sites (TUI `main_loop.rs`, `mobile_node::start_node_impl`)
  seed the users row with the install's current self nickname (both already `ensure_self_nickname`
  first), so a fresh account announces a named user row immediately. `intro_device_binding_request`
  and `mint_device_binding` already read `users.self_username`/`self_nickname` fresh, so the
  re-announce flows (intro; claim → `receive_device_binding_claim` → `set_user_display_seams`)
  pick up the new name with no further change. No display-name cache depends on the users row (contact-row names are
  resolved per `load_contacts` call), so no invalidation point was needed. Tests: `set_my_user_*`
  nickname update in unit_identity, set-self-nickname → users-row propagation in unit_nickname
  (lib 302). Committed as its own slice.
- **Group-message backfill (2026-09-26, one library slice; backlog §11.5):** gossipsub never
  replays, so on `SubscribeGroup` the node now also subscribes the derived `group:<group_id>:backfill`
  topic and publishes `GroupBackfillRequest { group_id, after }` where `after` is the group's
  `latest_group_sent_at` watermark (max stored `sent_at`, computed on demand — no schema change;
  `0.0` = full recent history). Any member that knows the group *and* holds history strictly newer
  than `after` answers (worst-case mesh amplification bounded by number of members ×
  `MAX_MESSAGE_HISTORY`; dedup at the requester absorbs overlaps) by re-publishing its stored rows —
  oldest-first, strictly-greater `sent_at` (`groups::load_group_messages_after`) — as ordinary
  `GroupMessage`s on the **main** group topic, so rows flow through `save_incoming_group_message`
  (unique-index + `nil:` dedup) and the UI regenerates from the DB exactly as for live traffic.
  Requests are anonymous control traffic, never persisted; deleted groups are never revived
  (`find_group` gate). Transport decision matched design intent (gossipsub for backfill queries,
  request_response reserved for calls). **Routing hazard recorded in AGENTS.md:** a backfill topic
  also passes `is_group_topic`, so `handle_swarm_event` checks `is_backfill_topic` FIRST.
  Both frontends already re-subscribe saved groups at startup (`main_loop.rs`, `mobile_node`), so
  backfill is strictly additive and transparent — no UI or FRB changes. Tests: topic helpers +
  request serialization (pure), watermark + bounded/oldest-first `load_group_messages_after` in
  unit_groups (lib 306). Committed as its own slice.
- **Call signaling, slices A–C (2026-10-02/03):** landed three slices ahead of the media lane.
  - **Transport (slice A):** a `request_response` lane (`/p2p-chat/call/1.0.0`, `CallSignal`,
    `CallSignalAck`) mirrored after device-binding; caller minted `call_id` (`gen_msg_id`);
    `CallSignal::new(kind: CallSignalKind, call_id)` echoes the id on every kind. The kind is a
    typed enum whose wire form is the lowercase variant name (`invite`/`accept`/`reject`/`end`),
    so an unknown token fails to decode instead of flowing through as an unchecked string; Dart
    and web callers still submit text, which `mobile_node::send_call_signal` parses at the
    boundary.
    The shared `calls::CallSession`/`CallState` machine is the canonical session model both
    frontends use: `outgoing(peer)` mints, `incoming(call_id, peer)` adopts an invite,
    `on_signal` mutates only when the echoed `call_id` matches (stale/foreign ids are no-ops),
    one session at a time. `SwarmEvent::CallInvite/CallAccepted/CallRejected/CallEnded` +
    `SwarmCommand::SendCallSignal` routed in `swarm_handler`. Kept **un-gated** (the reserved
    `calls` feature stays for the future media deps, exactly like device-binding shipped
    un-gated).
  - **TUI (slice B):** Contacts `c` rings the selected contact's best device; a Peer Info tab
    `c` rings the info owner (`start_call_for_tab`). Live sessions become a window overlay that
    swallows all input until it resolves (mirrors the device-binding prompt): Ringing `a`/`A`
    accepts, any other key declines; Calling `c`/`C`/Esc cancels; InCall Esc hangs up. Rendered
    via `call_overlay_text` + `render_popup_text` precedence (device prompt → call overlay →
    ad-hoc popup). `handle_call_event` adopts invites only when idle and drops
    settle/foreign-`call_id` signals. TUI bin 269.
  - **Flutter (slice C):** `api::start_call(peer_id) -> Result<String, String>` mints the session
    id Rust-side and queues the `invite`, returning the `call_id` (caller must not mint its own —
    id generation stays in Rust, matching TUI); `api::send_call_signal(peer_id, call_id, kind)`
    queues accept/reject/end. Both are FRB-exposed wrappers (`api/mod.rs`) over
    `#[flutter_rust_bridge::frb(ignore)]` `mobile_node` impls that `cmd_tx.blocking_send` a
    `SendCallSignal`, mirroring `send_device_binding_intro`. FRB 2.13 regen produced Dart
    `startCall`/`sendCallSignal`. The full-screen `CallScreen` takes over the event sink while
    open (like `DmChatScreen`, restored on dispose) and keys session events on `peer_id` + echoed
    `call_id` (`content`); non-call events forward downstream; a second incoming invite while one
    session is live is auto-declined (`reject`). The TUI mirrors this in
    `handle_call_event`: a foreign invite during a live call sends `reject` (so the other caller
    stops ringing) while a retransmit of the active call's own id is a no-op. Affordances:
    per-device call button in the Contacts table + an AppBar call action on PeerInfo; one
    `_activeCallId` guard in `home.dart`.
    `CallScreen` carries `@visibleForTesting` seams (`sendSignalOverride`,
    `state.deliverEvent`) like `SortContactsOverride`, exercised by 8 widget tests.
  - **Parity note:** Flutter keys on `event_type` + `peer_id` + `content` (call_id) — exactly how
    `call_event_json` fills the `SwarmEventJson` envelope Slice A added — so accept/decline/cancel
    transitions are wire-driven, not optimistic state guesses (Accept only optimistically flips
    to InCall locally; the peer's `call_accepted` is authoritative).
  - Tests: lib 323 (slice A state machine + handler arms), bin 269 (slice B overlay), Flutter 35
    widget tests (slice C). Committed per-slice. Slice D (docs) is this entry + KEYBOARD_SHORTCUTS.
