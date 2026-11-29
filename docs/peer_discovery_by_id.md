# Peer discovery by public ID (design)

Status: **shipped through phase 3** — 2026-11-29 (account-ID resolution in
phase 4 remains pending). Tracked in [`backlog.md`](backlog.md).

## Goal

Let a user add a remote, non-LAN peer from a public identifier instead of a
full dial string. The identifier starts as the peer's libp2p `PeerId`; account
`user_id` support is a later step (see [Identity mapping](#identity-mapping)).
The remote side must explicitly accept the relationship; no contact is persisted
before that decision. In every frontend, both participation in the public DHT
and the set of local addresses published there are user-controlled.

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

## Friend request and consent (phase 3 — shipped)

Discovery is not consent. The `/p2p-chat/friend-request/1.0.0` lane carries
`FriendRequest` payloads signed by the sender's **install** key (the same Noise
identity behind its `PeerId`), with `kind` either `invite` or `decision`.
Invites carry a request id, sender/target peer ids, a validated display label,
and an optional account `user_id` hint. Decisions echo the same request id and
carry `accept` or `decline`. Canonical length-framed signing bytes cover every
trust-relevant field, and verification binds the claimed sender to the peer the
request-response stream authenticated, so a valid signature from a different
install is still refused.

The receiver sees an accept/decline prompt; Rust owns validation and persistence:

- blocklist checks stay at the swarm boundary, fail-open like every other
  request-response lane, so a blocked peer never reaches friend-request policy;
- pending invites live only in memory with a one-hour TTL. The same `request_id`
  retransmitted by its own sender is idempotent and cannot open a second prompt;
- a decline consumes the prompt and writes no contact;
- acceptance writes a peer-level contact through the canonical trust path, and
  adds an owner-level `contacts` row only when a **locally verified** device→user
  mapping exists. The wire `user_id` hint is display-only; it is never trusted as
  an account mapping;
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

The first version resolves a device `PeerId`. Account `user_id` support needs a
signed mapping from account key to device peer IDs. Existing device-binding
claims already prove that relationship; reuse them instead of trusting a
claimed user ID. The phase 3 request may carry a signed but unverified hint;
Rust labels it `(unverified)` in the canonical notice rendered verbatim by the
TUI and Flutter, and never uses it to persist an owner-level contact. Defer
account-ID resolution until the device-ID path works.

## Implementation phases

1. **Shipped.** Enable signed Identify records; add the persisted tri-state and
   address selection, CLI/env plumbing, first-run prompt, and Settings toggles.
2. **Shipped.** Add an internal `LookupPeer { peer_id }` command plus
   `QueryResult` handling, address verification/filtering, and TUI/Flutter
   "add by ID" entry points. No wire-format change to messages.
3. **Shipped.** Add the signed friend-request lane, Rust policy, accept/decline
   UI in all three frontends, and consent-gated persistence. Any account hint
   is display-only and marked unverified by Rust.
4. **Pending.** Add account-ID resolution with signed device mapping so a
   claimed `user_id` can authorize an owner-level contact without a local
   verification seam.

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
  accept writing a contact only with a verified device→user mapping; plus TUI
  prompt precedence/pointer-ownership and Flutter dialog/Settings tests.
- Any new FRB/web binding needs a matching `src/web/methods.rs` arm and
  dispatch test, per the repo rule.
