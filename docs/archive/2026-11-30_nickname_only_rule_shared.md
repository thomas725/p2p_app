> **ARCHIVED** — historical record, not current behaviour.

# One shared nickname-only rule (2026-11-30)

The "nickname-only name update, not a chat row" rule lived in four places with
slightly different bodies: the swarm handler's wire-`GroupMessage` check, two
`SwarmEvent` matchers in `mobile_node`, and two inline field guards in the TUI
command processor. They had already drifted once — `mobile_node` compared the
DM body with `content.is_empty()` while the other paths used
`content.trim().is_empty()`, so a whitespace-only nickname DM could leak to
Flutter/web.

## Change

- `src/types.rs` owns the canonical predicate `is_nickname_only(content,
  nickname, has_attachment, has_reply)` plus `is_nickname_only` methods on
  `MessageEvent`, `GroupMessageEvent` and `SwarmEvent`. The `SwarmEvent` method
  covers broadcast, DM and group events.
- `src/mobile_node.rs::next_event` filters with `ev.is_nickname_only()`. This
  also closes a parity gap: nickname-only **broadcasts** were previously only
  guarded in the TUI and could reach Flutter as empty rows.
- `src/swarm_handler.rs::is_nickname_only_group_msg` delegates to the shared
  predicate.
- `src/bin/tui/command_processor.rs` uses `MessageEvent::is_nickname_only` /
  `GroupMessageEvent::is_nickname_only` instead of hand-written field checks.

No wire type, FRB/web binding, DB column or event shape changed; only which
events are treated as name updates did (broadcasts now match everywhere), and
the rule has one authority.

## Verification

- `cargo fmt --all`
- `cargo clippy -p p2p_app --lib --bins --tests --features test-utils`
- `cargo test --features test-utils -p p2p_app --lib is_nickname_only`
  (11 passed)
- TUI `command_processor::tests::test_handle_*` nickname/group suite (passed)
