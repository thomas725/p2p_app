# Group delivery indicators (closed)

ARCHIVED 2027-01-01 — closed by commit `918f6ff1`
(`feat(receipts): group delivery and read receipts (kinds 3/4)`).

## What the item was

Backlog P2: "Group delivery indicators — group rows hardcode
`ChatMessage.confirmed = false`; per-member acks would need a group ack
payload on the group topic."

## What shipped

- `GroupMessage` gains `ack_for` (kind-3 delivery) and `seen_for`
  (kind-4 read, opt-in) control fields on the group gossipsub topic.
  A member that newly persists a group row publishes its ack there;
  receipts are recorded + surfaced as `Receipt` events, never persisted
  as chat rows, never acked again.
- Receipt kinds 3/4 share the `message_receipts` table, so the batched
  `confirmed_message_ids` query decorates group rows too.
  `MobileGroupMessage.confirmed` is filled on history load; Flutter's
  group bubble finally renders the tick, and `GroupChatScreen` marks its
  newest inbound row seen through the same Rust-owned privacy gate.
- The TUI ticks group rows live (`apply_group_receipt_to_state`).
- FRB/web: `markGroupSeen` with drift-guard coverage.
- Tests: kind constants, e2e kind-3 round trip (24/24 swarm suite),
  Flutter group/messages/dm suites green.

## Deliberately out of scope

Per-member "who saw it" lists: kind-3/4 receipts are boolean decorations
like the DM kinds, keeping the one-row-per-peer/kind receipt model.
