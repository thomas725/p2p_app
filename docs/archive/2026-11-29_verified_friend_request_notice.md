> **ARCHIVED** — historical record, not current behaviour.

# Verified friend-request notice wording (2026-11-29)

Signed account proofs (phase 4) let a friend request resolve an owner-level
contact without a prior local binding, but Rust's canonical notice still printed
`claimed account {user_id} (unverified)` for every hint. A verified proof was
therefore shown with the same distrust wording as a bare, unsigned claim.

`friend_request::verify` now returns a `VerifiedFriendRequest<'_>` that carries
the verified account id alongside the original signed request. Its fields are
private, so callers cannot turn an unchecked proof into a verified label.
`incoming_notice` and `incoming_event` take that wrapper: a proof-bearing
request reads `verified account {user_id}`, while a proofless hint keeps the
`(unverified)` wording. The swarm handler verifies before building the event,
and the TUI's friend-prompt test helper follows the same path.

No wire type, FRB/web binding, DB column, signature bytes or trust decision
changed; only the Rust-owned display wording did. Rust tests cover both notice
variants and assert that the wrapper exposes the verified account id.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --features test-utils -- -D warnings`
- `cargo test --features test-utils`
- `python3 scripts/check_docs_links.py`

CI's all-features gate remains authoritative on this box: local `alsa-sys`
cannot build without system ALSA headers.
