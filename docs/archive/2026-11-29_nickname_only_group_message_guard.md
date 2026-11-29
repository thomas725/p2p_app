> **ARCHIVED** — historical record, not current behaviour.

# Nickname-only group message guard (2026-11-29)

Empty-content group messages that carry only a nickname (no attachment, no
reply) are name updates, not chat rows. The DM/broadcast paths already treated
them as nickname-only side channels, but incoming group messages were still
persisted by the swarm handler and could reach frontends as empty chat rows.

## Change

- `src/swarm_handler.rs`: `is_nickname_only_group_msg` detects nickname-only
  group wire messages. `handle_group_message` records the nickname, emits a
  nickname-only `GroupMessage` event for frontend nickname caches, and returns
  without saving an empty `group_messages` row or fetching attachments.
- `src/mobile_node.rs`: `is_nickname_only_group` filters nickname-only group
  events in `next_event`, so Flutter/web do not receive them as chat events;
  `process_event_for_mobile` continues to record the nickname from the event.
- `src/bin/tui/command_processor.rs`: nickname-only group messages return early
  after recording nickname/last-seen (landed in `fc07df3`).

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy -p p2p_app --lib --bins --tests --features test-utils` (local;
  full `cargo ct` blocked on this box by missing system ALSA headers)
- `cargo test --features test-utils -p p2p_app --lib is_nickname_only_group`
- Targeted TUI command-processor tests for nickname-only group handling
