> **ARCHIVED** — historical record, not current behaviour.

# Nickname-only payloads rejected at the persistence boundary (2026-11-30)

The shared `types::is_nickname_only` predicate (see
[`2026-11-30_nickname_only_rule_shared.md`](2026-11-30_nickname_only_rule_shared.md))
made the event *filter* consistent across the FRB poll, the web poller, the swarm
handler and the TUI. But `mobile_node::save_incoming_message` — the single write
path both Flutter transports call for incoming broadcast/DM rows — still trusted
its caller. A future transport or a new screen that bypassed `next_event` could
have written an empty chat row for a name update.

## Change

- `mobile_node::save_incoming_message` now refuses the canonical payload with
  `Err("nickname-only messages are name updates, not chat rows")`, before it
  touches the peer row or the message table.
- `AGENTS.md` records the rule and the single authority so the drift class
  (`content.is_empty()` vs `content.trim().is_empty()`) cannot come back.
- `tests/messages.rs` covers the rejection (whitespace-only body + nickname) and
  confirms a payload with a real body still saves.

Attachment-only rows (`content: ""` with an attachment descriptor) stay valid:
the predicate requires no attachment and no reply.

## Verification

- `cargo fmt --all`
- `cargo clippy -p p2p_app --lib --bins --tests --features test-utils`
- `cargo test --features test-utils -p p2p_app --test messages
  test_incoming_nickname_only_message_is_rejected`
