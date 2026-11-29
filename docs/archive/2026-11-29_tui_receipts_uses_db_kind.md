> **ARCHIVED** — historical record, not current behaviour.

# TUI receipts classify DB-known messages correctly (2026-11-29)

`handle_receipt` asked `is_dm_receipt` whether an acknowledgement matched an id
in the in-memory `dm_message_ids` queues. After a restart, or before a Direct
tab had ever been opened, those queues were empty. A receipt for an outgoing DM
was therefore treated as a broadcast receipt: the live delivery tick stayed off
and `message_receipts` persisted `kind = 0`, so later history loads kept
misclassifying it.

The canonical `messages::message_is_dm` already answers this from SQLite (only
sent rows participate). The TUI now consults it first and uses the pure
in-memory check only when the DB has no row yet or is unavailable — the same
rule the mobile path already used. Both the live tick and the persisted receipt
kind come from that single decision.

## Verification

- `test_handle_receipt_classifies_db_known_messages` persists a sent DM and a
  sent broadcast with fresh msg ids, calls `handle_receipt` with an empty live
  transcript, and asserts a DM tick only for the DM plus `kind = 1`/`kind = 0`
  in `message_receipts`.
- Existing pure `is_dm_receipt` tests still cover the live-only fallback.
