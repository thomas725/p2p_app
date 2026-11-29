> **ARCHIVED** — historical record, not current behaviour.

# Dependency and feature audit (2026-11-29)

A read-only audit found no genuinely unused direct dependency. The manifest
was tightened to declare what the code uses rather than relying on transitive
feature unification:

- QUIC was removed from the base `libp2p` feature list. The project's own
  `quic` feature now enables `libp2p/quic`; `default` and `mobile` include that
  feature, while a `basic` build stays TCP-only.
- `tokio/sync` and `tokio/time` are explicit. The swarm loop uses command
  channels and periodic ticks even when no discovery feature is enabled;
  relying on another crate to enable those features made a minimal build
  fragile.
- `clap` is optional and enabled by `web`, which the `p2p_chat_server` binary
  already requires. The TUI and mobile library do not link a CLI parser.
- `petname` uses `default-features = false` with `default-rng` and
  `default-words`. Name generation is unchanged; the unused CLI generator
  (`clap`/`clap_complete`) is gone from the lockfile.

The resolved versions of all libraries stayed the same; the only lockfile
change is the removal of `clap_complete` and the now-unused `petname`
dependencies on `clap`. No FRB or web API surface changed.

The dependency documentation was brought in line with the manifest: accurate
feature lists, purpose rows for the DM crypto crates and `clap`, the corrected
`libp2p-identity` pin rationale (0.3.1 is semver-compatible but not an urgent
move), and six direct `cargo outdated` rows including the compatible
`ratatui-textarea 0.9.5` patch that was not taken in this slice.

## Verification

- `cargo fmt --all`
- `cargo check --lib --no-default-features --features basic`
- `cargo clippy --all-targets --features test-utils`
- `cargo test --features test-utils --jobs 1`
- `cargo outdated --depth 1`

The full `cargo ct` all-features gate cannot run on this Linux box because
`alsa-sys` needs system ALSA headers that are not installed; CI remains the
authoritative all-features check.
