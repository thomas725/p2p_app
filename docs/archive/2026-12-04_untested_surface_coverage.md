> **ARCHIVED** — historical record, not current behaviour.

# Coverage for previously untested surfaces (2026-12-04)

Coverage showed two binary entry points at 0%: `src/bin/tui/key_probe.rs`
(0/77) and `src/bin/p2p_chat_server.rs` (0/46). Both were untested because
their logic lived inside terminal/CLI setup.

## Key probe

The raw byte loop in `key_probe::run()` interleaved `stdin` reads, escape
sequence tracking and `stdout` writes, so no rule could be exercised without a
tty. The decoder moved into a pure state machine:

- `KeyProbeDecoder::feed(u8) -> Decode` where `Decode` is `Quit`, `Mode(..)`
  or `Text(String)`.
- `run()` is now a thin read loop that writes whatever `feed` returns and
  flushes once per read.

The rules are covered by `tests/unit/unit_bin_tui_key_probe.rs`: byte labels,
each mode banner, mode/quit markers, printable vs control bytes, the CSI
introducer not terminating its own sequence, nested `ESC`, the 32-byte
over-long cap and the exact protocol bytes `switch_mode` writes.

## Server CLI

`validate()` (empty password, empty user, `:` in the user) and the clap surface
were extracted behaviourally without a server start. The tests live in
`tests/unit/unit_bin_p2p_chat_server.rs`: each flag round-trips, the defaults
stay loopback/8080, unknown flags fail, `--version`/`--help` map to their clap
error kinds, and `--public-dht` + `--no-public-dht` are now mutually exclusive
via `conflicts_with`.

Before this, passing both DHT flags silently let `no_public_dht` win; now clap
rejects the contradictory pair so the invalid state is unrepresentable at the
CLI boundary.

## Mobile event envelope

`mobile_node::event_to_json` is the one event contract both Flutter and web
consume, and several arms had no test: external addresses, NAT status, hole
punch, both device-binding directions, `file_received`, group message/invite,
peer-lookup results and both friend-request directions.

`tests/unit/unit_mobile_node.rs` now asserts the event type and every field a
frontend keys on (peer/content/nickname/msg_id/group_id/request_id/user_id/
device_pubkey/address), including the canonical Rust notices and the
`accept`/`decline` decision token.

## Headless CLI sender

`src/bin/p2p_chat.rs` (7/63) grew the same treatment for its pure helpers:
`extract_tcp_port` / `extract_udp_port` (one protocol each, `None` otherwise),
a JSON `BroadcastMessage` payload rendering as just its content, and a non-JSON
payload being shown verbatim. `handle_listen_addr_event` still needs a test DB,
so it stays out of the unit layer.

## Results

- `cargo test --bin p2p_chat_tui --features test-utils` — 569 passed
  (9 new).
- `cargo test --bin p2p_chat_server` — 10 passed.
- `cargo test --bin p2p_chat` — 6 passed (4 new).
- `cargo test --lib --features test-utils mobile_node` — 59 passed
  (7 new).
- `cargo clippy --all-targets --features test-utils` — clean.
