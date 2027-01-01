# Read Receipts

Read receipts are **opt-in** and off by default (`settings::read_receipts_enabled`).
They report that a message was viewed, not that it was merely delivered.

## Kinds

Receipt kinds are stable wire/DB values (`src/messages/receipts.rs`):

| Kind | Meaning |
|---:|---|
| 0 | Broadcast delivery ack |
| 1 | Direct-message delivery ack |
| 2 | Direct-message read/seen receipt |
| 3 | Group delivery ack |
| 4 | Group read/seen receipt |

`messages::is_seen_receipt_kind` is the Rust predicate for seen/read kinds (2 and 4).

## Policy

- `mark_dm_seen` / `mark_group_seen` return `Ok(false)` and send nothing when read
  receipts are disabled.
- When enabled, the sender queues a receipt on the normal message path; an offline
  peer simply never learns.
- A seen receipt implies delivery (`confirmed_message_ids` includes it); the UI may
  show a seen/read decoration in addition to delivery.

## Storage

Receipts are persisted in `message_receipts` (`msg_id`, `peer_id`, `kind`,
`confirmed_at`) and are idempotent on that tuple. `seen_message_ids` returns only
seen kinds (2/4) for a batched set of message ids.

## Frontends

- Flutter DM/group chats load seen ids in a batched call and update on live receipt
  events; group chat handles kind 2/4 as seen.
- TUI receipt summary counts kind 2/4 as seen.
- Web/FRB API exposes mark/load receipt operations used by the frontends.
