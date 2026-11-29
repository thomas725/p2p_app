> **ARCHIVED** — historical record, not current behaviour.

# Removed the test-only `seal_for_peer` wrapper (2026-11-29)

`e2e::seal_for_peer(peer_id, msg_id, body)` parsed a peer ID, derived the
recipient key and sealed a body, but production never called it: outgoing DMs
are sealed in place by `seal_dm_payload`, and the TUI's send path asks
`can_encrypt_to_str` whether a DM is encryptable. The wrapper survived only
because two unit tests exercised its parse and fallback branches.

The wrapper and its root re-export are gone. The tests now cover those branches
through `can_encrypt_to_str`: a valid Ed25519 peer ID is encryptable, an
unparseable string is not, and a valid SHA-256 multihash peer ID with no embedded
Ed25519 key falls back to plaintext. The actual seal/open round trip stays
covered by the existing `seal_body`/`open_body` tests.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` all passed with no warnings or failures.
