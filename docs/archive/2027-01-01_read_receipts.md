# Opt-in read receipts (closed)

ARCHIVED 2027-01-01 — closed by `3381241b` (Rust core) and `788f94b1`
(frontend wiring).

## What the item was

Backlog P2: "Read receipts (opt-in) — receipt plumbing already exists
(kinds 0/1); add a 'seen' kind with a privacy toggle in Settings."

## What shipped

- **Kind 2 ("seen")** end-to-end: wire field `DirectMessage.seen_for`,
  `SwarmCommand::SendSeenReceipt`, `SwarmEvent::Receipt.kind` (now
  authoritative: 0 broadcast ack, 1 DM ack, 2 seen — consumers persist it
  instead of re-deriving). Delivery conferences: a kind-2 row implies
  delivery (`confirmed_message_ids` covers it; `seen_message_ids` selects
  only kind 2).
- **Privacy policy in Rust**: `settings::read_receipts_enabled`, off by
  default; `api::mark_dm_seen` queues nothing while off. Incoming receipts
  are recorded either way.
- **Flutter**: Settings "Read receipts" toggle; opening a DM (or receiving
  one on screen) marks the newest inbound row seen; kind-2 events and
  history reload (one batched `dmSeenMessageIds` round trip) decorate own
  rows with an eye icon beside the delivery tick, via a screen-owned set.
- **TUI**: `v` Settings toggle + row; an inbound DM on its open tab queues
  the receipt; seen rows render a `(seen)` suffix.
- **Web**: `markDmSeen` / `dmSeenMessageIds` / `getReadReceipts` /
  `setReadReceipts` arms with drift-guard coverage.
- Tests: `tests/read_receipts.rs` (policy, persistence, kind semantics),
  swarm e2e seen round trip, Flutter widget tests (bubble eye rendering,
  DM mark-on-open, reload/live decorations).

## Deliberately out of scope

Group read receipts (the separate group-delivery-indicators P2 item) and
per-message "who saw it" lists: kind-2 is DM-only and boolean, keeping the
existing receipt model (one row per peer/kind) intact.
