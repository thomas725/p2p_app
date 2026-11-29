> **ARCHIVED** — historical record, not current behaviour.

# Removed the test-only outbox counter (2026-11-29)

`dm_outbox::count()` issued a separate `COUNT(*)` query but had no production
callers. The four tests that used it already need the complete pending-row list
to check the queued envelope, so the extra database round trip and public
helper were redundant.

The helper is gone; those assertions now use `pending()?.len()` and reuse the
returned rows where they also check the message id. Queueing, expiry filtering,
pruning, and removal semantics are unchanged.

## Verification

`cargo fmt --all`, `cargo clippy --all-targets --features test-utils` and
`cargo test --features test-utils` all passed with no warnings or failures.
