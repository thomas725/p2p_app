> **ARCHIVED** — historical record, not current behaviour.

# `CallSignal.kind` is a typed enum (2026-12-01)

`CallSignal.kind` was a `String` carrying one of four tokens (`invite`,
`accept`, `reject`, `end`). Every consumer re-derived the same mapping from
literals, and an unrecognized token flowed all the way into the swarm handler,
which had to answer a "unknown call-signal kind" ack — a state that could not
be represented once the value was parsed up front.

## Change

- `behavior::CallSignalKind` is the single mapping between the four intents and
  their wire tokens (`#[serde(rename_all = "lowercase")]`, `as_str`, `Display`,
  `FromStr`). `CallSignal` no longer derives `Default`; the struct-level
  `serde(default)` was replaced by field-level defaults on the two optional
  fields (`timestamp`, `descriptor`), so `kind` and `call_id` are required.
- `CallSession::on_signal`, `swarm_handler::{media_ends_for_signal,
  call_event_for_signal, handle_call_signal}`, and both TUI call paths
  (`command_processor`, `input_processor`) match the enum. `call_event_for_signal`
  is now total (returns `SwarmEvent`, not `Option`) and the handler acks
  `ok: true` unconditionally, since an unknown kind can no longer reach it.
- The Dart/web boundary is unchanged in shape: `send_call_signal(peerId,
  callId, kind: String)` keeps text on the wire and parses it with `FromStr`
  inside `mobile_node::send_call_signal`, returning an error for an unknown
  token before anything is queued.
- No FRB regeneration: `CallSignal`/`SwarmCommand`/`SwarmEvent` are not in
  `frb_generated.rs`.

## Verification

- `cargo fmt --all`
- `cargo clippy -p p2p_app --lib --bins --tests --features test-utils`
- `cargo test --features test-utils -p p2p_app --lib call` (36 passed)
- `cargo test --features test-utils -p p2p_app --lib behavior` (12 passed)
- `cargo test --features test-utils -p p2p_app --bin p2p_chat_tui call` (22 passed)
- `tests/unit/unit_web_mod.rs::send_call_signal_rejects_unknown_kind_at_the_web_boundary`
