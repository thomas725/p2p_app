> **ARCHIVED** — historical record, not current behaviour.

# Public-DHT friend requests resolve accounts with signed device proofs (2026-11-29)

Phase 3 shipped the signed friend-request lane with a `user_id` hint that was
display-only. Acceptance could add an owner-level `contacts` row only if the
peer was *already* bound into an account locally, so a fresh public-`PeerId`
friend could never become an account contact without a separate device-binding
round trip. Phase 4 closes that gap.

`FriendRequest` now carries an optional self-contained
`FriendRequestAccountProof`. It reuses the canonical device-binding claim bytes
(`user_id ‖ device_pubkey ‖ claim_id`) and also carries the account pubkey, so a
receiver can verify the proof without consulting local `users` or
`device_bindings` rows. Both the invite and the signed decision include the
sender's proof, so each side can resolve the other account on acceptance.

The proof is verified in two layers:

- `identity::verify_account_device_proof` derives `user_id` from the supplied
  account key and checks the account-key signature over the exact device claim;
- `friend_request::verify` checks that the device key derives the
  Noise-authenticated `sender_peer_id`, that the proof's user id matches the
  request hint, and that the proof is covered by the install-key signature over
  canonical length-framed request bytes.

On acceptance Rust materializes the account root (`ensure_user_root`), saves the
verified device binding with the account-key path only, and then adds the
owner-level contact. Repeated accepts with fresh claims are idempotent; a peer
already bound to a different account is rejected. A bare `user_id` hint still
writes no owner row, and a pre-existing local mapping remains the backward-
compatible fallback. No new FRB/web binding was needed: TUI snapshots the proof
from the pending invite before queueing its decision, while the swarm handler
uses the stored invite or the incoming decision.

## Verification

`cargo ct` and the friend-request test slice were green at the implementation
checkpoint (`24c64a4`). The full Rust, Flutter and docs-link gates were rerun
before closing the phase.
