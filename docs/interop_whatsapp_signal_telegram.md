# WhatsApp / Signal / Telegram / Tox interoperability (research)

Status: **research / proposal** (not implemented). This document maps what is
technically and legally possible, and how it could fit p2p_app's architecture.

## Goal

Let a p2p_app user exchange messages with contacts who use WhatsApp, Signal,
Telegram, or Tox (e.g. Trifa), without forcing those contacts to install
p2p_app.

This is desirable but **not the same problem for each network**:

| Network | Official third-party interop | Unofficial bridge/client | Practical difficulty |
|---|---|---|---|
| WhatsApp | Yes, but EU-only, DMA-gated, Meta-approved partners, E2EE required | Possible (WhatsApp Web / Multi-Device libs), but ToS/risk/maintenance heavy | High |
| Signal | No public interop program | Possible only as a linked/secondary device bridge; Signal has actively resisted interop | Very high |
| Telegram | No DMA-style interop; Bot API is official for bots, not for impersonating a user account | MTProto user-client libs exist, but risky for normal user accounts | Medium for bots, high for user-account parity |
| Tox (Trifa, qTox, etc.) | N/A — Tox is an open P2P protocol (no central owner) | Existing Tox clients/bridges interoperate by speaking Tox; Matrix bridge exists (`mx-puppet-tox`) | Medium-high (a whole second P2P stack), but no ToS/partner gate |

## Constraints from this project's architecture

p2p_app is not a centralized messenger. Relevant existing properties:

- **Identity is local/libp2p** (`identity.rs`, `e2e_encryption.md`): peers are
  libp2p peer IDs / account devices, not phone numbers.
- **DMs are sealed libp2p payloads**; groups/broadcasts are plaintext by design.
- **Store-and-forward is an outbox of sealed bytes** (`dm_outbox.rs`), not a
  server inbox.
- **Frontends are display/control surfaces** (TUI/Flutter/Web); protocol logic
  belongs in Rust.
- **Web frontend is a display client** (`web_frontend.md`), never a node.

Implication: interoperability should be implemented as a Rust **bridge adapter
layer** that maps external identities/messages to p2p_app conversations, not as
frontend-specific hacks.

## Option A — Official WhatsApp interoperability (EU DMA)

WhatsApp has rolled out DMA third-party chats in Europe (one-to-one, then group
chats with approved partners). This is the only official WhatsApp path.

What it means:

- Available to WhatsApp users in the European Region who opt in.
- Third-party apps must be approved/onboarded by Meta and meet technical and
  security requirements.
- Meta requires the same level of end-to-end encryption as WhatsApp for
  interoperable chats.
- Current public evidence shows approved partners (BirdyChat/Haiket/Balsio era),
  not arbitrary open-source self-hosted bridges.
- Scope is still limited to supported chat features and rollout constraints.

Fit for p2p_app:

- **Only viable for an EU product effort with a legal/compliance track.**
- p2p_app would need a WhatsApp interop adapter that speaks Meta's interop
  interface, not WhatsApp Web scraping.
- Good long-term direction for WhatsApp, but not something a small self-hosted
  node can "just enable".

Decision needed: do we want to pursue DMA partner onboarding for WhatsApp in EU,
or only unofficial bridges?

## Option B — Matrix/mautrix-style bridges (practical self-hosted path)

The mature ecosystem for Signal/WhatsApp/Telegram bridging is Matrix bridges
(notably mautrix). They work by running a bridge service that logs in to the
external network and mirrors chats into another system.

### WhatsApp (unofficial)

- Typical mechanism: WhatsApp Multi-Device/Web protocol library.
- mautrix-whatsapp is active (bridgev2).
- Risk: unofficial; account/session restrictions and protocol churn.

### Signal (unofficial)

- Typical mechanism: link as a secondary Signal device (or use signal-cli/libsignal-backed tooling).
- mautrix-signal is active (bridgev2).
- Hard limits: bridge operator/homeserver can see decrypted bridged content;
  Signal E2EE ends at the bridge device. Registration as a new primary account is
  not supported by the bridge; linking is the normal path.
- Signal has publicly opposed DMA-style interop weakening its model.

### Telegram (unofficial/user-client or bot)

- Bot API is official for bots; it cannot impersonate a normal user and only sees
  bot-eligible messages.
- MTProto user-client bridges can mirror normal chats but carry account-risk and
  API/ToS complexity.
- mautrix-telegram exists (Go rewrite/bridgev2 line per Matrix docs).

### Architectural fit

A Matrix bridge stack would solve protocol churn faster, but it introduces a
Matrix homeserver/bridge operational dependency. That conflicts with p2p_app's
small, self-hosted, no-central-server direction unless made optional.

Possible shapes:

1. **Embed/sidecar bridge process** (not recommended first): heavy ops, separate DB/runtime.
2. **Bridge gateway service** (recommended for experiments): optional Rust service
   that talks to mautrix/signal-cli/whatsapp libs and exposes a narrow local API
   to p2p_app.
3. **Native Rust adapters** (long-term): implement per-network adapters in Rust;
   highest maintenance cost.

## Option C — Tox / Trifa (open P2P protocol, different stack)

Tox is an open, serverless P2P messenger protocol (own DHT, UDP/TCP, friend
IDs / Tox IDs, NaCl/libsodium crypto). **Trifa** is an Android Tox client; other
clients include qTox, uTox, Toxic, Antidote, etc. "Interoperability with Trifa"
effectively means interoperability with the **Tox network/protocol**.

What this means compared to WhatsApp/Signal/Telegram:

- **No central owner / no ToS gate.** Tox is an open protocol; interop is a
  technical problem, not a partner-approval problem.
- **Different P2P stack.** Tox is not libp2p: it has its own DHT, onion routing
  for friend requests, identity (long-term Tox ID / nospam / public key), and
  message semantics. Speaking Tox means embedding or bridging a Tox
  implementation, not reusing p2p_app's libp2p transport.
- **Existing implementations.** The reference C implementation is `c-toxcore`
  (TokTok). There are also alternative implementations/bindings (e.g.
  `toxcore-go`, Rust bindings/crates in varying maturity). Existing bridges
  include `mx-puppet-tox` (Matrix puppet bridge), showing the bridge pattern is
  workable.
- **Trifa/Zoxcore extensions (important).** TRIfA (Android) and TRIfA Material
  (desktop) are Tox clients, but they use Zoxcore's c-toxcore fork which adds
  non-standard extensions: Message V2/V3 with high-level ACK/resend, Filetransfer
  V2/V2a, push-message support via companion apps (Tox Push Msgs / ToxProxy
  offline relay), NGC groups (history sync, files, A/V), H265, etc. Plain
  c-toxcore compatibility covers baseline Tox chats/files/calls; full "works
  like Trifa" interop would also need to decide which of these fork extensions to
  support (and accept fork divergence / maintenance).
- **Decision (2026-12-23):** target the **Zoxcore c-toxcore fork** (not plain
  TokTok c-toxcore) because Trifa compatibility is the main concern, including
  future A/V interop. Integrate in-process behind a `feature = "tox"` (off by
  default) to avoid build bloat and avoid an IPC hop for media frames; accept
  rebuild-per-target.

Possible shapes:

1. **Native Tox adapter in Rust** (long-term): embed/bind a Tox core (FFI to
   c-toxcore, or a mature Rust Tox crate) behind the same `InteropAdapter`
   boundary. Highest integration, but pulls in a second network stack and its
   bootstrap/DHT/UDP behavior.
2. **Tox bridge sidecar/gateway** (lower first step): run a Tox client/daemon as
   an opt-in local service exposing a narrow local API to p2p_app (same shape as
   Option B). Avoids linking Tox into the p2p_app node process.
3. **Matrix/bridge relay** (ops-heavy): bridge Tox via Matrix (`mx-puppet-tox`)
   — conflicts with p2p_app's no-central-server direction.

Identity/mapping notes:

- A Tox friend is identified by Tox public key / Tox ID (plus nospam/checksum),
  not a libp2p peer ID. Store as `external_contacts` with
  `transport=tox` (namespaced), never overload `peers.peer_id`.
- Tox has its own E2EE; bridged/native-Tox messages would be Tox-E2EE to the Tox
  peer, while native p2p_app DMs remain p2p_app-E2EE. Provenance must be clear.

Status: **no implementation, no local prototype**. Needs a feasibility spike:
pick a maintained Tox core (c-toxcore vs toxcore-go vs Rust crate), confirm
mobile/Android buildability and license, then prototype send/receive 1:1 text.

## Recommended direction

### Phase 0 — Document and scope (now)

- Treat interoperability as **optional adapters**, off by default.
- Keep p2p_app identity/protocol unchanged.
- Define a common Rust `InteropAdapter` boundary.

### Phase 1 — Telegram bot adapter (lowest risk)

- Add a Telegram Bot API adapter for bot conversations/channels where appropriate.
- Map Telegram chat/user IDs to p2p_app contact records with an explicit
  `transport=telegram` namespace.
- Do not claim user-account parity.

### Phase 2 — Experimental Signal/WhatsApp linked-device bridge

- Run as an explicit opt-in sidecar/gateway with clear warnings:
  - external-network ToS/account risk;
  - bridge sees decrypted content for bridged chats;
  - not E2EE-equivalent to native p2p_app DMs.
- Store mapping/state in a separate SQLite namespace/table set.
- Surface bridge status in TUI/Flutter settings.

### Phase 3 — WhatsApp DMA interop track (only if EU/compliance goal)

- Legal/compliance/product decision first.
- Implement Meta reference-offer client only for approved scope.

## Proposed Rust design

Add a transport abstraction (names illustrative):

```rust
pub enum ExternalTransport { TelegramBot, SignalBridge, WhatsAppBridge }

pub struct ExternalIdentity {
    pub transport: ExternalTransport,
    pub external_id: String,   // phone/chat id, namespaced
    pub display: String,
}

pub trait InteropAdapter {
    fn send(&self, to: &ExternalIdentity, msg: Outbound) -> Result<()>;
    fn poll_events(&self) -> Result<Vec<Inbound>>;
}
```

Rules:

- Never mix external IDs with libp2p peer IDs.
- Persist mapping as `external_contacts` / `external_messages` tables, not by
  overloading `peers.peer_id`.
- Preserve provenance (`transport`, external id, bridge account) in UI.
- Apply existing blocklist/notification policy after mapping.
- Make all secrets/config opt-in and local-only; never upload.

## Security / privacy / UX warnings (must be explicit)

- Bridged chats are **not** the same as p2p_app native E2EE DMs.
- A Signal/WhatsApp bridge that links a device can read bridged messages.
- Phone-number networks leak metadata different from libp2p peer IDs.
- Unofficial clients may violate ToS or break without notice.
- EU DMA interop is region/partner/feature constrained.

## Suggested backlog items

- [ ] Design `external_contacts` schema and transport namespace.
- [ ] Telegram Bot adapter (send/receive text/media subset).
- [ ] Bridge gateway protocol (local JSON-RPC/HTTP) for Signal/WhatsApp sidecars.
- [ ] Tox/Trifa feasibility spike: choose maintained core (c-toxcore / toxcore-go / Rust crate), confirm Android/Flutter build + license, prototype 1:1 text send/receive.
- [ ] Tox adapter (native or sidecar) behind `InteropAdapter`, mapped as `transport=tox`.
- [ ] Settings UI: enable adapter, show account/link status, show warnings.
- [ ] Message provenance labels in TUI/Flutter/Web.
- [ ] Threat-model doc update for bridged transports.

## Current implementation status (2026-12-23, this machine)

Implemented (feature-gated `tox`, Zoxcore `c-toxcore` submodule at `vendor/c-toxcore`, build via `scripts/build-toxcore.sh`):
- `src/interop/` boundary (`ExternalTransport::Tox`, namespaced identity, inbound mapping) + `interop/store.rs` + `api/interop.rs`.
- DB migration `2026-12-23-000000_external_interop` (`external_contacts`, `external_messages`, `tox_savedata`) and `2026-12-23-000001_tox_msgv3_pending`.
- `ToxNode` FFI/wrapper: savedata load/save, public bootstrap, friend add, 1:1 text, typed msg (HIGH_LEVEL_ACK), msgv3 id, tracked msgv3 payload parse/send, file transfer FFI (`as_raw`/`iterate_with`), auto-accept friend requests.
- Background `interop::service` (started/stopped by mobile node lifecycle when `tox` enabled): persists savedata, bootstraps public DHT, stores inbound messages by friend public key, auto-ACKs tracked msgv3, resends pending msgv3.
- `tox_trifa_smoke` bin (`--features tox`): prints Tox ID, bootstraps public DHT, listens/sends tracked msgv3 to `--peer`.

Verified evidence (local):
- Public DHT bootstrap: `bootstrap_accepted=4 self_connection_status=2` (ignored test `tox_public_dht_bootstrap_connects`).
- 1:1 text round trip, msgv3 id + high-level ACK round trip, msgv3 tracked+ACK resend/auto-ack service tests, DATA file transfer round trip, FTV2-kind round trip (`zoxcore_tox_ftv2_file_transfer_round_trip`).
- Two independent smoke processes over public DHT exchanged tracked msgv3 + ACK both ways (IDs/logs captured in session; both `dht_connection_status=2`).

Not proven / still missing:
- **No exchange with an actual Trifa/Trifa Material client** (no Trifa peer on this machine). Manual step: run `tox_trifa_smoke --save tox.bin` (note Tox ID), add ID in Trifa, rerun with `--peer <trifa_tox_id> --message ...`; confirm Trifa receives and reply is logged.
- A/V, NGC, full Trifa wire semantics beyond minimal tracked/ACK+FT framing, Android/UI packaging.
- `tox_trifa_smoke` compiles but is not clippy-clean under `--all-targets` (pre-existing strict-lint constraint); lib tox code is clippy-clean.

Build/run note: `scripts/build-toxcore.sh` builds vendored Zoxcore to `target/toxcore/prefix` (applies `scripts/patches/c-toxcore-zoxcore-stdio.patch`). Use `TOXCORE_LIB_DIR=target/toxcore/prefix/lib64 LD_LIBRARY_PATH=target/toxcore/prefix/lib64:/nix/store/...libsodium.../lib`.

## Feasibility overview (what's possible)

| Network | Best realistic path | What it would give | Main blockers / caveats | Implementation status |
|---|---|---|---|---|
| WhatsApp | EU DMA partner integration (official) or opt-in Web-bridge sidecar (unofficial) | DMA: legit WA↔p2p_app chats for EU opted-in users. Bridge: self-hosted text/media mirroring. | DMA: EU-only, partner approval, compliance, limited scope. Bridge: ToS/ban risk, churn, bridge sees plaintext. | none |
| Signal | Opt-in linked-device sidecar/gateway only | Send/receive Signal chats for a linked account. | No official interop; bridge sees decrypted bridged content; registration/primary-account limits; ToS/fragility. | none |
| Telegram | Bot API adapter first; MTProto user-client only as risky opt-in | Bot: stable bot chats/channels (not user-account parity). MTProto: normal-account mirroring. | Bot cannot impersonate a user. MTProto carries account/ToS/API risk. | none |
| Tox / Trifa | Feasibility spike → native Tox adapter (c-toxcore/Zoxcore fork via FFI or mature impl) or local sidecar; Matrix relay not preferred | 1:1 Tox chats/files/calls with Tox users (Trifa/qTox/etc.); Trifa-full means supporting Zoxcore fork extensions. | Second P2P stack (DHT/UDP/crypto/IDs), fork divergence (NGC/msgv3/push), Android/FFI packaging, provenance. No ToS gate. | none |

**Suggested order (if ever implemented):** Telegram Bot adapter (lowest risk) →
Tox feasibility spike/prototype (open protocol, but heavy) → Signal/WhatsApp
opt-in bridge gateway → WhatsApp DMA track only if an EU/compliance goal exists.

## Sources

- WhatsApp DMA third-party chats (EU), Nov 14, 2025: https://about.fb.com/news/2025/11/messaging-interoperability-whatsapp-enables-third-party-chats-for-users-in-europe/
- WhatsApp third-party group chats (EU), Dec 4, 2026: https://about.fb.com/news/2026/12/messaging-interoperability-whatsapp-brings-group-messaging-to-third-party-chats-in-europe/
- European Commission DMA messaging interoperability: https://digital-markets-act.ec.europa.eu/developer-portal/messaging-interoperability_en
- Commission DMA review (Apr 28, 2026): https://digital-strategy.ec.europa.eu/en/news/review-highlights-digital-markets-act-remains-fit-purpose-and-has-positive-impact
- BEREC opinion on Meta reference offers (Mar 2025): https://www.berec.europa.eu/system/files/2025-03/BoR%20%2825%29%2021%20BEREC%20Opinion%20on%20Meta%27s%20reference%20offers.pdf
- Matrix bridge overview (mautrix status/risks): https://matrixdocs.github.io/docs/bridges/overview
- mautrix-signal docs (linked device, bridge sees plaintext): https://matrixdocs.github.io/docs/bridges/signal
- mautrix backfill behavior: https://docs.mau.fi/bridges/general/backfill.html
- Meta DMA compliance report (interoperability work): https://transparency.meta.com/sr/meta-compliance-report-2025

*Notes:* The WhatsApp DMA rollout is real but constrained (EU, opt-in, approved
partners, E2EE requirement). Signal/Telegram do not offer equivalent open
user-to-user interop; practical non-DMA paths are bridges with explicit risks.
