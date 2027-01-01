# Chat transcript export (closed)

ARCHIVED 2027-01-01 — closed by commit `45784099`
(`feat(export): Rust-owned chat transcript export in TUI and Flutter`).

## What the item was

Backlog P2: "Chat transcript export (text/JSON) beyond the location GPX
export — Rust-owned formatter, both frontends."

## What shipped

- `src/export.rs`: one canonical Rust formatter for all three scopes
  (broadcast / DM / group). Lines are shaped like the on-screen transcript:
  `{date} [{sender}] {body}` with the hydrated body (attachment chip, edited
  marker, `[e2e]` prefix), tombstones skipped, newest-cap + oldest-first like
  the history loaders. Scope rule mirrors the search facade.
- FRB `api::messaging::export_chat_transcript` (sync) + web
  `exportChatTranscript` (routed + drift-guarded).
- Flutter: an export action on all three chat screens through a file-picker
  seam (`util/chat_export.dart`); Dart never formats anything.
- TUI: `Ctrl+X` on the three chat tabs writes
  `transcript_<scope>_<epoch>.txt` under the working directory; shortcut
  bars document it.
- Integration tests (`tests/export_transcript.rs`, 5 tests) cover labels,
  ordering, scope isolation, tombstones, canonical body and the cap.

## Deliberately out of scope

A JSON format variant was named as an option in the backlog item; only the
text format shipped. If a machine-readable export is ever needed, add a
format enum in `src/export.rs` — the row loading and scope plumbing are
already in place.
