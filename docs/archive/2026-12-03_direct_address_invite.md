> **ARCHIVED** — historical record, not current behaviour.

# Direct address invite (2026-12-03)

Peers with a publicly reachable address can bootstrap a connection without DHT
lookup. A direct invite is a signed, time-limited, address-carrying token:
Rust builds and verifies it, frontends only collect addresses/text and render
the Rust-owned result. Accepting an invite only queues dials; it never
persists a contact and never sends a friend request. After the dial connects,
the user can send the normal signed friend request through the existing flow.

## What shipped

- `src/direct_invite.rs` defines the versioned invite (`version: 1` JSON),
  length-framed signing bytes opened by the signing-domain label
  `p2p-chat-direct-invite-v1`, canonical address normalization,
  generation, verification and accept. Addresses are normalized to dialable
  multiaddrs carrying `/p2p/<local-peer-id>`; IP:port and multiaddr inputs are
  accepted. Verification checks JSON shape, version/intent, peer id, peer-bound
  addresses, issued/expiry window, local blocklist, self-targeting, and the
  Ed25519 signature against the invite's advertised public key.
- Rust-owned helpers expose reachable/listen candidates
  (`directInviteCandidates`), generate a signed invite
  (`generateDirectInvite`), and verify+queue dials (`acceptDirectInvite`).
  `generate_default`/`generated_notice` give the TUI a no-UI-address-selection
  path.
- The FRB/web surface mirrors the same methods. Web params are
  `GenerateDirectInviteParams` and `AcceptDirectInviteParams`; the no-param
  drift guard covers `directInviteCandidates`, and web dispatch tests cover all
  three routes/param shapes.
- TUI Settings/Info: `Ctrl+G` generates a default invite and shows the
  Rust-formatted notice; `Ctrl+V` opens a modal accept prompt. Invalid invites
  keep the prompt text for correction; Esc cancels. Help/shortcuts document the
  bindings.
- Flutter Settings adds "Generate direct invite" and "Accept direct invite"
  cards. Generate fetches Rust candidates, lets the user select/add a public
  IP:port or multiaddr, copies the signed invite to clipboard, and shows it.
  Accept pastes/verifies/dials and shows the Rust notice. The NodeApi/FRB/HTTP
  transports and fake test double implement the same methods.

## Design decisions

- Invites are bootstrap data, not account authority. They prove the sending
  install intended to be reached at those addresses during that validity
  window; they do not create trust, contacts, or friend requests.
- Address normalization and peer-binding happen in Rust before signing and
  again before dialing. A front end cannot smuggle in an address bound to a
  different peer id.
- Expired, not-yet-valid, malformed, tampered, blocked, and self-targeted
  invites are rejected before any dial command is queued.
- The TUI default generator uses current candidates; Flutter exposes candidate
  selection because manual public IP:port entry is the common NAT case.
