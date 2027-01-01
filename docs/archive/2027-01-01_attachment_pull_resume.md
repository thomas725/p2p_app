# Attachment pull resume (closed)

ARCHIVED 2027-01-01 — closed by commit `feat(files): resume interrupted
attachment pulls from the last chunk` (see `git log` for the exact sha).

## What the item was

Backlog P2: "Resume interrupted attachment pulls — `.part` partials are
GC'd at the next restart instead of resumed from the last chunk."

## What shipped

- `ReceivingFile::new` resumes a chunk-aligned `.part` within the
  advertised size instead of always discarding it; torn (misaligned) or
  oversized partials are still discarded. `finalize` hash-verifies, so a
  bad resume cannot corrupt the store.
- The files-lane meta response derives its first chunk request from the
  resumed progress and finishes without requesting anything when the
  partial is already complete.
- The attachment GC's incomplete sweep spares partials that a stored
  message or share manifest still references, so resume survives restarts
  beyond the one-minute grace window.
- Coverage: `tests/attachment_resume.rs` (3 integration tests).

## Deliberately out of scope

No cross-restart in-flight registry: after a restart nothing re-starts a
pull by itself; resume kicks in when the message is re-fetched (chip
re-opened / manifest re-applied). An auto-retry daemon would be a separate
slice.
