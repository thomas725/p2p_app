# Dependencies

Every direct dependency, why it is here, and where it is pinned.

**Regenerate from the manifest:** the table below is derived from
`Cargo.toml` + `Cargo.lock`. `Cargo.lock` is the authority on the *resolved*
version; `Cargo.toml` is the authority on the *requirement*.

> **Note (2026-12-20):** plain `cargo outdated --depth 1` fails in
> cargo-outdated's temp probe (it rewrites direct deps to latest, resolving
> `libsqlite3-sys` 0.41.0 against diesel 2.4.1's `<0.41` cap — a links
> conflict). Workaround: `cargo outdated --depth 1 --exclude libsqlite3-sys`
> runs clean; diesel's cap is the real blocker for 0.41+.

## Networking and protocol

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `libp2p` | `=0.57.1` | 0.57.1 | The whole peer-to-peer layer: transports, muxing, discovery, and the eight `request_response` protocols. Base features: `tokio`, `gossipsub`, `noise`, `macros`, `tcp`, `yamux`, `request-response`, `serde`, `json`, `cbor`, `ping`. Optional — enabled by `basic` and the protocol feature groups. QUIC is no longer implicit: the separate `quic` feature enables `libp2p/quic` and is part of `default`/`mobile`. |
| `libp2p-identity` | `=0.3.0` | 0.3.0 | Keypair generation and peer-id derivation. Kept on libp2p 0.57.1's exact identity line so the whole tree shares one `libp2p-identity` (and therefore one `PeerId` type); 0.3.1 is semver-compatible but not an urgent move. |
| `tokio` | `1.53.1` | 1.55.0 | The async runtime libp2p runs on. Features: `macros`, `rt-multi-thread`, `io-util`, `io-std`, `sync`, `time`; `web` adds `signal` for Ctrl-C. `sync` and `time` are declared explicitly because the swarm loop uses channels and ticks even in minimal builds. 1.54.1 also carries the `AsyncFd` I/O-safety fix (RUSTSEC-2026-0386, patched from 1.53.3). |
| `axum` | `0.8` | 0.8.9 | The web frontend's HTTP + WebSocket server (`src/web/`). Features: `ws`, `json`, `query`, `tokio`, `http1`. Optional — behind `web`. |
| `tower-http` | `0.7` | 0.7.1 | Static-file serving and CORS for the web server (`ServeDir`/`ServeFile`, `CorsLayer`). Features: `cors`, `fs`. Optional — behind `web`. |
| `futures-util` | `0.3` | 0.3.34 | `Stream`/`Sink` combinators, used to split the axum WebSocket. Optional — behind `web`. |
| `base64` | `0.22` | 0.22.1 | RFC 7617 `Authorization: Basic` decoding and the session-cookie MAC encoding for the web frontend's auth. Optional — behind `web`. Already in the tree via libp2p (0.22.1 and 0.23.1), so this adds no new crate. |
| `subtle` | `2` | 2.6.1 | Constant-time comparison of the Basic password and the session-cookie MAC, so auth cannot be probed byte-by-byte by timing. Optional — behind `web`. Already in the tree. |
| `clap` | `4` | 4.6.10 | Command-line parsing and `P2P_WEB_*` env fallbacks for the `p2p_chat_server` binary. Features: `derive`, `env`. Optional — behind `web`, which the server binary requires; the TUI and mobile library do not link it. |
| `network-interface` | `=2.0.5` | 2.0.5 | OS network-interface enumeration (name, MAC, IPv4/IPv6) for the Settings network-details view on desktop and Android. Pinned: the `show()` shape (`Vec<NetworkInterface>` with per-address `Addr::V4/V6`) is what `net_diag::group_interfaces` folds. |

> The old `futures` umbrella crate was replaced by `futures-util` — the
> project only needs the stream/sink traits, not the executor.

## Persistence

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `diesel` | `^2.3` | 2.4.0 | The ORM and query builder for SQLite. Features: `sqlite`, `returning_clauses_for_sqlite_3_35`, `chrono`. 2.4.0 widened the `libsqlite3-sys` range to `>=0.17.2, <0.41.0`, unblocking the security-fixed 0.39 line. |
| `diesel_migrations` | `^2.3` | 2.4.0 | Embeds and runs the SQL migrations in `migrations/` at startup. |
| `libsqlite3-sys` | `0.39` | 0.39.1 | Native SQLite FFI. Feature `bundled` compiles SQLite in, which Android needs. Optional — behind `sqlite_bundled`. 0.39.1 carries the RUSTSEC-2026-0459 fix; 0.40.0 is out but is a semver-incompatible bump. |
| `chrono` | `0.4.45` | 0.4.45 | Timestamps for the `TIMESTAMP` columns. Feature `clock`. |

## Serialization

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `serde` | `1.0` | 1.0.229 | Derives for every wire and row type. Feature `derive`. |
| `serde_json` | `1.0` | 1.0.154 | The JSON codec for the direct-message lane and the web server's request bodies. |
| `sha2` | `0.11` | 0.11.3 | SHA-256 for content-addressed attachments: an attachment's `file_id` is the hex digest of its bytes. The lock also keeps `sha2 0.10.9` for `snow → libp2p-noise`, whose requirement has not moved. |

## Frontends

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `ratatui` | `=0.30.2` | 0.30.2 | The TUI's rendering library. Optional — behind `tui`. |
| `ratatui-textarea` | `0.9` | 0.9.5 | The multi-line text input widget. Optional — behind `tui`. `default-features = false` with `crossterm` only, so no unused backend is compiled. |
| `crossterm` | `=0.29` | 0.29.0 | Terminal raw mode, key events, mouse capture, and OSC 52 clipboard output (`src/clipboard.rs`). Optional — behind `tui`; feature `osc52` enables the clipboard command. |
| `cpal` | `0.18` | 0.18.2 | The opt-in TUI microphone/speaker adapter (`src/bin/tui/call_audio.rs`). Behind `tui-audio`, which is **not** in `default` or `tui`: the headless server, the Android library and normal TUI builds compile no `cpal` code. On Linux the `tui-audio` build needs ALSA headers (`libasound2-dev`); CI installs them because its canonical gates use `--all-features`. |
| `flutter_rust_bridge` | `=2.13.0` | 2.13.0 | The FFI bridge for the Flutter app. Pinned exactly: FRB's codegen and the Rust crate must agree on the version. Optional — behind `mobile`. |

## Naming, formatting, and crypto helpers

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `petname` | `3.0` | 3.2.0 | Generates the fallback display names for peers with no nickname. `default-features = false` with `default-rng`/`default-words` keeps name generation and drops the unused CLI generator (`clap`/`clap_complete`). |
| `unicode-width` | `0.2` | 0.2.3 | Display-width measurement, so table cells pad correctly for wide characters. Optional — behind `tui`, so the minimal headless build compiles no unused dependency. |
| `num-traits` | `0.2` | 0.2.19 | `ToPrimitive` for safe `f64 → i64` timestamp truncation — the project denies `as` conversions. Also present transitively via `chrono`/X.509 parsing, but code calls it directly. |
| `tracing` | `=0.1.44` | 0.1.44 | Structured logging; libp2p emits through it. Optional — behind `tracing`. |
| `tracing-subscriber` | `=0.3.23` | 0.3.23 | The log formatter/filter. Optional — behind `tracing`; feature `env-filter` parses `RUST_LOG`. |
| `color-eyre` | `=0.6.5` | 0.6.5 | Error reporting with context and a readable backtrace. |
| `ed25519-dalek` | `3.0` | 3.0.0 | Ed25519 → X25519 scalar/Montgomery conversion for sealed DM recipient and sender keys (`src/e2e.rs`). Also present transitively via `libp2p-identity`, but called directly. |
| `x25519-dalek` | `3.0` | 3.0.0 | Static and ephemeral X25519 key agreement for the DM envelope. Feature `static_secrets`. |
| `hkdf` | `0.13` | 0.13.0 | HKDF-SHA256 expands the X25519 shared secret into the ChaCha20-Poly1305 message key. |
| `chacha20poly1305` | `0.10` | 0.10.1 | AEAD seal/open for sealed DM payloads (`src/e2e.rs`). `default-features = false` with `alloc`. |
| `getrandom` | `0.4` | 0.4.3 | Ephemeral X25519 keys and nonces for each sealed DM. Older 0.2/0.3 lines remain transitive under other crates. |

## Development dependencies

| Crate | Requirement | Resolved | Why it is here |
|---|---|---|---|
| `tempfile` | `3` | 3.27.0 | Scratch databases and directories in tests. |
| `serial_test` | `4` | 4.0.1 | Serializes the tests that touch the shared SQLite file. |
| `tower` | `0.5` | 0.5.3 | `ServiceExt::oneshot` for testing the web server's HTTP routes as a service. Feature `util`. |
| `tokio-tungstenite` | `0.29` | 0.29.0 | A WebSocket client for the web server's end-to-end frame-protocol test. Held at 0.29 on purpose: axum's `ws` feature already pulls `tokio-tungstenite 0.29 → tungstenite 0.29`, so moving this test-only client to 0.30 would compile a second tungstenite tree (plus `sha1` 0.11 and `rand` 0.10). Revisit when axum moves. |

## Known dependency state

### `cargo audit` — clean

`cargo audit` exits 0. `.cargo/audit.toml` is **comment-only**: no advisory is
silently ignored. Three rows remain, all allowed *warnings*:

| Crate | Advisory | Why it is acceptable |
|---|---|---|
| `chrono` 0.4.45 | RUSTSEC-2026-0543 (unmaintained) | No fixed upgrade is published. Replacing the `TIMESTAMP` column type would churn the diesel schema and every frontend for an advisory with no fix to take. |
| `paste` 1.0.15 | RUSTSEC-2024-0436 (unmaintained) | A build-time proc-macro pulled in by `libp2p-mdns → if-watch → netlink-packet-core`. Benign, and it is core libp2p's dependency, not ours. |
| `yoke-derive` 0.8.3 | yanked | A transitive yanked release with no fix published. |

Everything else has been fixed upstream and pulled in. Recent rounds:

- **2026-11-29** — a dependency/feature audit found no unused direct
  dependency, but tightened the manifest to the features the code actually
  uses: `tokio/sync` and `tokio/time` are explicit (the swarm loop needs them
  even in minimal builds), QUIC is enabled only by the local `quic` feature,
  `clap` is optional behind `web`, and `petname` drops its CLI generator. The
  lockfile loses `clap_complete`; no resolved library version changes. This
  slice also corrected the purpose/feature tables and the six-row outdated
  table. See [`archive/2026-11-29_dependency_feature_audit.md`](archive/2026-11-29_dependency_feature_audit.md).
- **2026-11-27** — `url 2.5.8 → 2.5.9` (RUSTSEC-2026-0592: stack overflow in
  `Url::origin()` on nested `blob:` URLs) and its companion
  `form_urlencoded 1.2.2 → 1.2.3`. Both are transitive (`multiaddr` and
  `hickory-proto`), so this was a lockfile-only change with no source edits.
  The same day's compatibility sweep also took `clap 4.6.9 → 4.6.10`
  (`clap_builder 4.6.7 → 4.6.10`) and `sha2 0.11.1 → 0.11.2`; those are
  patch releases with no source or manifest change.
- **2026-11-17** — `diesel 2.3.14 → 2.4.0` and `diesel_migrations 2.3.2 →
  2.4.0` (diesel widened the `libsqlite3-sys` range to `<0.41.0`), then
  `libsqlite3-sys 0.38.2 → 0.39.1` (RUSTSEC-2026-0459: C SQLite
  CVE-2026-119375), `libp2p-gossipsub 0.50.0 → 0.50.1` (RUSTSEC-2026-0534:
  unbounded backoff state from PRUNE messages for unknown topics) and
  `quinn-proto 0.11.18 → 0.11.19` (RUSTSEC-2026-0524: long Retry token can
  panic or exhaust memory). Lockfile-only companions: `quinn-udp 0.5.15 →
  0.5.16` and `rustix 1.1.5 → 1.1.6`. The only manifest change was the
  `libsqlite3-sys` requirement.
- **2026-10-29** — `ctutils 0.4.2 → 0.4.7` (RUSTSEC-2026-0385: non-constant-time
  mask generation and `u128` comparisons; patched from 0.4.4) and
  `tokio 1.53.1 → 1.54.1` (RUSTSEC-2026-0386: `AsyncFd` constructors violate I/O
  safety; patched from 1.53.3). `ctutils` is transitive
  (`digest 0.11 → curve25519-dalek → ed25519-dalek → libp2p-identity`), so it
  moves only through the lockfile.
- **2026-10-21** — **rustls 0.23.45 → 0.23.46** and
  **rustls-webpki 0.103.15 → 0.103.16**, clearing five advisories
  (RUSTSEC-2026-0346/0347/0348/0349 and RUSTSEC-2026-0382).

### `cargo outdated` — informational (use `--exclude libsqlite3-sys`)

The 2026-10-29 → 11-01 dependency round cleared every lockfile-only row
(`diesel 2.3.14`, `ratatui-textarea 0.9.3`, `serde_json 1.0.154`,
`tokio 1.54.1`), deliberately moved the pinned `libp2p` from 0.57.0 to 0.57.1
(a patch release that pulled no subcrate version changes, so the protocol code
is untouched), took `tower-http 0.6.11 → 0.7.1` (no code change —
`ServeDir`/`ServeFile`/`CorsLayer` kept their shape — and no new transitives),
and finally moved `sha2 0.10 → 0.11.1`.

That `sha2` bump needed **no source change**: `hash_bytes` in `src/files.rs`
still compiles and the hex digest is byte-identical, which the existing
`files::tests::hash_bytes_is_lowercase_hex_sha256` test pins down.

The tree carries two `sha2` lines — our direct `0.11.3`, and `0.10.9` under
`snow 0.10 → libp2p-noise`. That duplicate cannot be removed from this repo:
`snow` 0.10 (still the newest release) requires `sha2 ^0.10`, while
`libp2p-identity`/`ed25519-dalek` already require `^0.11`, and Cargo never
unifies across semver-incompatible majors. Downgrading our own requirement to
`0.10` would not help either — the `0.11` line would stay for the identity
stack — so the repo stays on the newer line and the lock collapses to a single
`sha2` on the next `cargo update` after a `snow` release moves to 0.11.

As observed 2026-12-14, `cargo outdated --depth 1` errors with a
`libsqlite3-sys` links conflict in cargo-outdated's temp probe (`diesel 2.4.1`
vs `libsqlite3-sys 0.41.0`): the probe rewrites direct dependencies to their
latest versions in a temp copy, so it resolves 0.41.0 for our direct dep
against diesel's `<0.41` cap and gives up. The workaround
`cargo outdated --depth 1 --exclude libsqlite3-sys` (verified 2026-12-20)
skips that resolution and reports the rest. Fresh direct rows from that run
(2026-12-20, none a security advisory; ★ = semver-compatible lockfile bump
available):

| Crate | Locked | Compat | Latest | Status |
|---|---|---|---|---|
| `base64` | 0.22.1 | — | 0.23.1 | Held: 0.22 matches libp2p's line. |
| `chacha20poly1305` | 0.10.1 | — | 0.11.0 | DM envelope dep; incompatible major. |
| `chrono` | 0.4.45 | ★ 0.4.46 | 0.4.46 | Lockfile-only bump available. |
| `getrandom` | 0.4.3 | ★ 0.4.4 | 0.4.4 | Lockfile-only bump available. |
| `hickory-resolver` | 0.26.3 | — | 0.26.4 | Held on libp2p 0.57.1's line. |
| `libp2p-identity` | 0.3.0 | — | 0.3.1 | Exact pin on libp2p's identity line. |
| `serde` | 1.0.229 | ★ 1.0.230 | 1.0.230 | Lockfile-only bump available. |
| `tokio` | 1.54.1 | ★ 1.54.2 | 1.54.2 | Lockfile-only bump available. |
| `tokio-tungstenite` | 0.29.0 | — | 0.30.0 | Dev-only, held for axum `ws` lockstep. |
| `tracing` | 0.1.44 | ★ 0.1.45 | 0.1.45 | Lockfile-only bump available. |
| `tracing-subscriber` | 0.3.23 | ★ 0.3.24 | 0.3.24 | Lockfile-only bump available. |

The previously reported direct rows (2026-12-03, none a security advisory) were:

| Crate | Locked | Newer | Status |
|---|---|---|---|
| `base64` | 0.22.1 | 0.23.1 | Held: 0.22 matches libp2p's line; 0.23 is already in the tree via another dep. |
| `chacha20poly1305` | 0.10.1 | 0.11.0 | DM end-to-end envelope dep (US-042); semver-incompatible bump, no advisory. |
| `libp2p-identity` | 0.3.0 | 0.3.1 | Conservative exact pin matching libp2p 0.57.1's identity line; 0.3.1 is semver-compatible but not an urgent move. |
| `libsqlite3-sys` | 0.39.1 | 0.40.0 | Semver-incompatible; the security-fixed 0.39 line is in use. |
| `tokio-tungstenite` | 0.29.0 | 0.30.0 | Test-only client, held in lockstep with axum's `ws` feature — 0.30 adds a second `tungstenite` tree for no behavioural gain. Revisit when axum moves. |

The full `cargo outdated` output also lists transitive rows. Those are not
actionable here — they move when their parent moves.

### `cargo audit` is the only hard dependency gate

The dependency workflow (`dependencies.yml`) fails on any advisory that is
not ignored in `.cargo/audit.toml`. `cargo outdated` is **informational**: it
exits 0 by default and its rows include transitive pins no repo change can
move, so it must not gate the workflow.

### Unused-dependency spot check

- 2026-12-13: `cargo machete --with-metadata` reported no unused dependencies
  for the workspace scan (it emitted a metadata error for the out-of-workspace
  vendored `vendor/snow-0.10.0` patch directory, but completed the scan).

## Conventions

- **Pin what must not drift.** `libp2p`, `libp2p-identity`, `flutter_rust_bridge`,
  `ratatui`, `crossterm`, `tracing`, `tracing-subscriber`, and `color-eyre`
  use `=` requirements: a silent minor bump in any of them changes the
  protocol or the FFI contract.
- **Range what is safe to range.** `diesel`, `serde`, `chrono`, `axum`,
  `tokio`, and the rest use caret requirements.
- **A new dependency needs a row in this file** — say what it is for, and
  whether it is behind a feature flag.
