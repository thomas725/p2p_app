# Peer discovery by public ID (design)

Status: **shipped through phase 4** — 2026-11-29. The completed change is
recorded in
[`archive/2026-11-29_public_dht_account_proof.md`](archive/2026-11-29_public_dht_account_proof.md).

## Goal

Let a user add a remote, non-LAN peer from a public identifier instead of a
full dial string. The identifier starts as the peer's libp2p `PeerId`; account
`user_id`s ride a signed device proof (see [Identity mapping](#identity-mapping)).
The remote side must explicitly accept the relationship; no contact is persisted
before that decision. In every frontend, both participation in the public DHT
and the set of local addresses published there are user-controlled.

## User story

- As a user, I can open Settings/Info and see the same Rust-owned network
  status (reachability, AutoNAT, relay, DHT, last connection) in TUI and
  Flutter/web, so I can tell whether public-DHT discovery is working.
- As a user, I can choose DHT/discovery mode (Off/Public/Private) in Settings
  (and in Flutter's first-run setup) and see the same Rust-owned mode subtitle
  in TUI and Flutter/web, so the trade-off is clear before I go online.

## Why the current dial surfaces are not enough

Every existing connect path needs a location:

- TUI `d`, Flutter Settings, and `api::dialPeer` require a full multiaddr.
- mDNS only works on the LAN.
- Bootstrap/relay entries in [`network_config.rs`](../src/network_config.rs) are
  validated as multiaddrs; relays must end in `/p2p/<peer-id>`.
- Identify learns addresses only **after** a connection exists.
- Device binding ([`identity.rs`](../src/identity.rs)) signs a claim about a
  peer that is already reachable; `user_id` is public-key-derived but is not a
  routable address.

So a `PeerId` alone needs a resolution step: `PeerId → reachable addresses`.

## Decision: public DHT peer routing, no private DHT network

Hosting our own bootstrap/DHT swarm is not feasible right now. We will use the
public IPFS/Amino DHT instead.

The public DHT is **not** a general key/value store. Its value record validators
accept only `/pk/<peer-id>` and `/ipns/...`; other prefixes are rejected. Our
current announce in `swarm_handler::maybe_announce` writes a custom
`/p2p-chat/peer/<peer-id>` JSON record, so that record cannot be relied on for
public discovery. It stays useful for diagnostics and for any future private
swarm, but the public path uses **peer routing**:

1. `libp2p-kad`'s `get_closest_peers(peer_id)` performs the `FIND_NODE` walk.
2. Successful results contain `PeerInfo { peer_id, addrs }`.
3. We take the entry whose `peer_id` equals the requested ID, verify/filter the
   addresses, and dial with the expected `/p2p/<target>` suffix.
4. Relay circuit addresses are dialed as-is; AutoNAT/DCUtR may then upgrade to
   a direct connection. The Noise handshake still proves we reached the right
   identity.

To be found, our node must keep its current addresses in the peerstores of the
DHT servers closest to us. That means connecting periodically while opted in;
it is not achieved by the custom value record.

## Signed Identify peer records

Enable Identify's signed peer record support unconditionally in
[`behavior.rs`](../src/behavior.rs): the behaviour signs
`{ peer_id, sequence, addresses }` with the local libp2p key and includes it in
Identify. Recipients can verify that the addresses belong to the Peer ID rather
than trusting unsigned `listenAddrs`.

This is local protocol hardening, not a network mode:

- no new daemon or dependency;
- no connection to a third party;
- no user prompt;
- it signs only addresses already revealed in Identify.

Caveat: `identify::Config::new_with_signed_peer_record` in the pinned libp2p
emits the legacy Rust envelope. `libp2p-core` has `*_interop` constructors for
the Go/JS standard, but Identify 0.48 does not expose them. Treat public-IPFS
interop as best-effort: if servers ignore the record they fall back to the
unsigned address list, and the Noise handshake remains the identity authority.

## DHT routing cache

Public-DHT routing hints are cached in the separate `dht_routing_cache` table
(`peer_id`, addresses JSON, `last_seen`, `last_success`, `source`) so a
restart/cold start can dial recent hints before the first DHT walk. The cache is
routing-only: it is never surfaced as a contact/peer row and is only warmed when
public DHT is enabled and LAN-only mode is off. Empty/invalid hints are ignored,
rows expire/are capped, and successful connections refresh `last_success`.

Both frontends show the current cached-hint count in Network details (shared
Rust `net_diag` snapshot / `getDhtRoutingCacheCount` API/web method).

User story: as a user with public DHT enabled, after restarting the app I want
recently seen DHT peers to be dialed again automatically so discovery can
recover faster without manual dialing; I can also see how many routing hints are
cached in network diagnostics.

## Identify contact gating (public DHT safety)

Commits: `a4ca888d`, `ac26da53`, `95dd8bf8` (dnsaddr/test), `1623610a` (bootstrap
IDs + RSA), `ea4bbdbb` (identify gating/log spam), `370000fb` (raw-connection
contact/greeting fix).

When public DHT is enabled we connect to public bootstrap nodes and Kademlia
walks the IPFS DHT, so we also connect to many unrelated libp2p/IPFS peers.
Several paths turned them into p2p_app "contacts":

- `handle_identify_received` (`src/swarm_handler.rs`) added every identified
  peer's addresses to Kademlia (correct), but also saved the peer to the DB and
  added it as a gossipsub explicit peer (wrong for public DHT) (`ea4bbdbb`).
- `PeerConnected` handlers in `src/mobile_node.rs` and
  `src/bin/tui/command_events.rs` saved/greeted every connected peer before
  Identify proved it was a p2p_app node (`370000fb`).
- Disconnect event rendering resolved display names via `get_peer_display_name`,
  which created peer rows/petnames for unknown DHT peers (fixed by non-creating
  display-name lookups in `src/nickname.rs` / `src/connected.rs`).

Fix: keep `kad.add_address(...)` for routing, but only save/announce/greet a
peer after Identify confirms it advertises a `/p2p-chat/` protocol
(`is_p2p_app_peer`). The swarm Identify handler now emits `PeerDiscovered` and
sends the nickname greeting for confirmed app peers; raw `PeerConnected` only
updates connection bookkeeping/session counts. Display-name lookups must not
create peer rows for unknown peers.

Supporting bootstrap fixes: `ac26da53` enabled libp2p DNS (`dns` feature +
`SwarmBuilder::with_dns()`) because the default bootstrap list uses
`/dnsaddr/bootstrap.libp2p.io/...` addresses; `1623610a` refreshed two stale
bootstrap peer IDs against current `_dnsaddr.bootstrap.libp2p.io` records and
enabled `libp2p-identity` `rsa` so RSA-keyed bootstrap peers can complete the
handshake. `a4ca888d` made bootstrap/connection-failure logs distinguish
disabled/not-configured, timeout, denied, refused, unreachable, and other
errors; noisy per-event "DHT bootstrap completed" progress logs were removed in
`ea4bbdbb`.

## Public DHT opt-in

Joining the public DHT is the privacy decision and must stay explicit. Default
installs remain local/mDNS-only. Precedence (from `bootstrap_addrs`) stays:

1. LAN-only mode wins outright — no public bootstrap, even if enabled.
2. `P2P_BOOTSTRAP` wins when set, even when empty.
3. Persisted bootstrap entries from `network_config.rs`.
4. Public IPFS bootstrap nodes when public DHT is enabled.

The new persisted choice is a tri-state in `app_settings`, following the
existing `lan_only` accessor pattern in [`settings.rs`](../src/settings.rs):
`unset`, `enabled`, `disabled`. A second setting,
`public_dht_addresses`, holds a validated list of IP strings to publish. An
empty list means **any available** address — the default — so the user can
either accept Rust's full external/listen selection or limit it to chosen
interfaces/addresses. The same choice is exposed in the TUI Info tab and the
web/Flutter Settings screens; it is never a mobile-only toggle. Relay circuit
addresses are still appended when a relay reservation is the only reachable
path; the explicit list restricts the direct IP addresses we advertise, not the
operator's relay configuration.

### Frontend contract

- First start with `unset` shows a prompt **before** the node starts:

  > Public peer discovery lets friends find you by Peer ID through public
  > IPFS bootstrap nodes. It connects to those nodes and shares your reachable
  > addresses. You can keep the app local to your LAN instead.
  >
  > **Enable public discovery** / **Keep local only**

- The answer is stored and the node starts with that choice.
- Settings later offers the same toggle. The swarm is built once, so a change
  applies on the **next node start**; offer an explicit restart action where it
  is safe to interrupt active sessions.
- Every frontend's Settings surface offers **Any available** versus an
  explicit list of IP addresses drawn from the network-details interface rows
  (or entered in the TUI's canonical picker). The list is validated and
  canonicalised in Rust; unknown/corrupt values fall back to "any available"
  rather than publishing an invalid address.
- Declining leaves mDNS, manual multiaddr dials, and configured relays working.
- `p2p_chat_server` accepts `--public-dht` as a friendly alias for
  `P2P_PUBLIC_DHT=1`. CLI/env remain overrides for headless and automated use.

## Peer ID lookup (phase 2 — shipped)

Lookup is a command/result pair, not a contact write. The frontend submits a
`PeerId` string; Rust parses it, rejects blocklisted or malformed IDs, and starts
`kad.get_closest_peers(peer_id)`. The matching `PeerInfo` entry's addresses are
canonicalised: an address without a `/p2p/...` suffix gets the expected target
appended, an address carrying a different peer ID is dropped, relay circuits are
kept intact, duplicates are removed, and the list is capped. The first usable
address is handed to the existing canonical `Dial` path so "add by ID" is a
single action; the full candidate list is returned for feedback.

The result event is `PeerLookupResult { peer_id, addresses, error }`. It is
deliberately ephemeral — no contact is persisted and no friend request is sent
until the user explicitly asks for one. A failed lookup keeps the prompt open in
the TUI and shows a snackbar in Flutter so the user can correct the ID.

Entry points: TUI Info tab `Ctrl+D` opens a modal "Look up peer ID" prompt;
Flutter Settings has a "Find a peer by ID" field. Both go through the shared
FRB/web `lookupPeer` binding. The canonical dial path still owns blocklist
checks on the actual connection.

A TUI query owns the prompt until its result arrives: `Ctrl+D` is a no-op while
one is in flight, and only the result matching the armed ID may close the prompt
or write the popup. Late or cancelled results are ignored, so a stale lookup
cannot overwrite an unrelated notice.

## Friend request and consent (phases 3–4 — shipped)

Discovery is not consent. The `/p2p-chat/friend-request/1.0.0` lane carries
`FriendRequest` payloads signed by the sender's **install** key (the same Noise
identity behind its `PeerId`), with `kind` either `invite` or `decision`.
Invites carry a request id, sender/target peer ids, a validated display label,
an optional account `user_id` hint, and an optional self-contained
`account_proof`. Decisions echo the same request id, carry `accept` or
`decline`, and include the responder's own proof so the inviter can resolve the
account too. Canonical length-framed signing bytes cover every trust-relevant
field, including the proof's account key, device key, claim id and signature.
Verification binds the claimed sender to the peer the request-response stream
authenticated, so a valid signature from a different install is still refused.

The receiver sees an accept/decline prompt; Rust owns validation and persistence:

- blocklist checks stay at the swarm boundary, fail-open like every other
  request-response lane, so a blocked peer never reaches friend-request policy;
- pending invites live only in memory with a one-hour TTL. The same `request_id`
  retransmitted by its own sender is idempotent and cannot open a second prompt;
- a decline consumes the prompt and writes no contact;
- acceptance always writes a peer-level contact through the canonical trust
  path. An owner-level `contacts` row is added only when the signed
  `account_proof` verifies (or the device was already locally bound into a
  verified account). A bare wire `user_id` hint is display-only; Rust labels it
  `(unverified)` in the canonical notice that both frontends render verbatim,
  and it is never trusted as an account mapping. A verified proof is labelled
  `verified account {user_id}` in that same notice; `verify` returns an opaque
  `VerifiedFriendRequest` so an unchecked proof cannot be presented as verified;
- answered outbound invites only accept a decision from the original target, so
  a stale or foreign decision cannot add a contact.

The frontends stay thin: TUI Info-tab `Ctrl+F` sends a signed invite to the last
successfully looked-up peer, and an incoming invite opens a modal prompt
(`a` accept, `d`/Esc decline). Flutter's Settings exposes the same action after
a successful lookup and shows an `AlertDialog` for incoming invites; web mirrors
`sendFriendRequest` and `respondFriendRequest` as JSON methods. A remote accept
lights up the roster after Rust has already persisted it. This is analogous to
device binding's intro/claim split, but for social contacts rather than device
ownership.

## Identity mapping

Account `user_id`s reuse the device-binding claim shape rather than trusting a
claimed id. Each request may carry a `FriendRequestAccountProof` with:

- the account `user_id` (the peer id derived from the account key),
- the protobuf account public key,
- the protobuf install public key the claim binds,
- a fresh claim id, and
- the account-key signature over `user_id ‖ device_pubkey ‖ claim_id`.

`identity::verify_account_device_proof` checks that the account key derives the
claimed `user_id` and that its signature covers this exact device key. The
friend-request verifier additionally checks that the device key derives the
Noise-authenticated `sender_peer_id` and that the proof's user id matches the
request hint. Verification needs no local `users` or `device_bindings` row.

On acceptance Rust materializes the account root with `ensure_user_root`, saves
the verified device binding with `None` as the sender (account-key path only),
and adds the owner-level contact. A repeated accept with a fresh valid claim is
idempotent; a device already bound to a different account is rejected. A proof
that is absent or invalid never authorizes the owner row — an already-known
local mapping remains the only fallback. Proofless hints stay labelled
`(unverified)` in Rust's canonical notice; a verified proof is labelled
`verified account {user_id}` there instead. Both frontends render it verbatim.

## Implementation phases

1. **Shipped.** Enable signed Identify records; add the persisted tri-state and
   address selection, CLI/env plumbing, first-run prompt, and Settings toggles.
2. **Shipped.** Add an internal `LookupPeer { peer_id }` command plus
   `QueryResult` handling, address verification/filtering, and TUI/Flutter
   "add by ID" entry points. No wire-format change to messages.
3. **Shipped.** Add the signed friend-request lane, Rust policy, accept/decline
   UI in all three frontends, and consent-gated persistence. Any proofless
   account hint is display-only and marked `(unverified)` by Rust.
4. **Shipped.** Add account-ID resolution with a self-contained signed device
   proof so a claimed `user_id` can authorize an owner-level contact without a
   local verification seam. Rust's canonical notice labels the verified id as
   `verified account {user_id}`; proofless hints keep `(unverified)`.

## Non-goals

- Hosting a private DHT/bootstrap swarm or rendezvous service.
- Automatically accepting a discovered peer as a contact.
- Making a `PeerId` itself into a routable address.
- Database at-rest encryption (tracked separately).

## Tests

- Settings accessor and bootstrap-precedence tests for the tri-state and
  LAN-only/cli/env overrides.
- Identify construction test asserting signed peer records are enabled.
- Pure selection tests for `PeerInfo` → dial address (expected `/p2p/<target>`
  suffix, foreign peer-ID rejection, relay circuit preserved, deduplication and
  cap). Blocklist filtering is tested at the command/API boundary.
- TUI and Flutter widget tests for the first-run prompt and next-start label.
- TUI/Flutter entry-point tests for `Ctrl+D` / "Find a peer by ID" submitting the
  canonical `LookupPeer` command and reopening the prompt on a failed result.
- Friend-request tests for signature/kind agreement, observed-peer binding,
  request-id idempotency, blocklist gating, decline writing no contact, and
  accept writing a contact only with a verified device→user mapping; plus
  account-proof coverage for no-local-seam resolution, proof tampering,
  signature coverage, repeat acceptance and conflicting account rejection, TUI
  prompt precedence/pointer-ownership and Flutter dialog/Settings tests.
- Any new FRB/web binding needs a matching `src/web/methods.rs` arm and
  dispatch test, per the repo rule.
