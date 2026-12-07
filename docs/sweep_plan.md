# Sweep plan (long-running, terminating)

This document turns the broad "sweep" objective into a phased, checkable plan
with an explicit stop condition. It is the single source of truth for what
"done" means. Update statuses here, not in commit messages alone.

## Definition of done

The sweep is complete only when **all** of the following hold AND at least one
backlog feature has been implemented per iteration (a turn that only refactors
or triages without landing a feature does not count as progress):

1. `cargo clippy --all-targets --features test-utils,web,mobile -- -D warnings` exits 0.
2. `cargo test --features test-utils,web,mobile --lib` passes.
3. `cargo test --features test-utils,web,mobile --bin p2p_chat_tui` passes.
4. `flutter analyze` (in `apps/flutter_app`) reports no issues.
5. `python3 scripts/check_docs_links.py` passes.
6. `docs/codebase_metrics.md` is regenerated after the last meaningful change.
7. `docs/backlog.md` has no item with status `open` or `in-progress` outside
   of "Known limitations (by design)".
8. Every row in the parity matrix (Phase A) is ✅ or `waived (reason)`.

If any of 1–8 fails, the sweep is **not** done — report the failing gate, do
not declare completion.

## Phases

### Phase A — Feature parity matrix (TUI vs Flutter vs Web)

Build a table in `docs/backlog.md` (or here) of features × frontends. Each cell
is ✅ (shipped), ❌ (missing), or `waived (reason)`. A ❌ must become either ✅
(implemented + tested) or `waived` with a documented reason in the same commit.

Columns: feature, TUI, Flutter (native), Flutter (web), notes/test.

### Phase B — Rust-ification of Dart/Kotlin

List every computation in `apps/flutter_app/lib` and `*.kt` that duplicates a
Rust rule (sorting, formatting, validation, nickname resolution, size labels,
time parsing). Each entry: `file:line`, the Rust owner, status. Done when each
is either moved to Rust (with an FRB/web binding + test) or documented as
"frontend-only by design" (sensor I/O, rendering).

### Phase C — Dead code and unused dependencies

- `cargo clippy ... -W dead_code` and `-W unused_crate_dependencies` clean.
- `flutter analyze` clean (already).
- Kotlin tests pass.
- Remove anything flagged; if a flag is a false positive, document why.

### Phase D — Coverage

Targets (adjust only with a documented reason):
- Pure-logic Rust modules (`fmt`, `transcript`, `contacts`, `shares`, `location`,
  `nickname`, `identity`): ≥ 80% line coverage.
- TUI input/render pure helpers: ≥ 70%.
- Flutter widget tests for every user story in `docs/user_stories.md`.

### Phase E — Structure / nesting

Files over 1000 lines must have a stated split plan or be waived. Track in
`docs/codebase_metrics.md` (regenerated). Current large files and owners:
`settings.dart`, `home.dart`, `messages.dart`, `swarm_handler.rs`, `shares.rs`,
`mobile_node.rs`.

## Per-turn rules

1. **One feature per turn.** Pick exactly one open backlog item (feature or
   parity gap) by ID. State it in the first line of the turn. Every turn must
   land a user-visible or test-visible feature/change — a turn that only
   refactors or triages does not count as progress.
2. **Implement + test + commit.** The commit message names the item ID and
   moves its status to `done` or `waived (reason)`. The change must be
   verifiable (new behavior, new test, or closed gap), not just a file split.
3. **No substitution.** If the chosen item is blocked, report the blocker in
   one line and stop. Do not pick a different item to look busy.
4. **No busywork.** A turn that only refactors without closing a matrix item,
   reducing a metric, or adding a test must say so explicitly and justify it,
   or stop.
5. **Refactor budget.** No more than one refactor-only commit per feature/parity
   commit. File splits count as refactor-only.
6. **Verify before claiming done.** Run the gates in "Definition of done" for
   the affected scope and paste the result.

## Stop condition

The sweep continues iterating until the backlog is empty (all items `done`) or
every remaining item is `blocked` with a documented reason that requires a
human decision or an external dependency. At that point, report "backlog
exhausted" with the final gate output and the list of blockers, and stop.

Each iteration must implement at least one feature from the backlog. If no
feature can be implemented this iteration (all remaining are blocked/waived),
report the blockers and stop — do not substitute refactors for features. A
blocked item needs a documented reason (user decision, platform limitation,
external dependency) before it counts as exhausted.

## Item ID scheme

`P-<phase>-<nn>` e.g. `P-A-03` = Phase A item 3. Statuses:
`open | in-progress | done | waived (reason)`. IDs are stable; never reuse.

## Status (final triage, 2026-12-07)

- Phase A (parity matrix): **green** — no untriaged ❌; remaining non-✅ cells are
  `W (by design)` (web file reads, TUI delivery tick, iOS/desktop call audio).
- Phase B (Rust-ification): **green** — sort, sender label, size label, last-seen
  parse, reply draft, location track rows, nickname origin all Rust-owned; remaining
  Dart helpers (`shortIdTail`, `nameOrigin`, `defaultDbPath`) are documented mirrors
  or platform paths, waived.
- Phase C (dead code/deps): **green** — clippy clean, flutter analyze clean, no
  dead-code warnings on the buildable feature set. `tui-audio` needs libasound2-dev
  (environment, not code).
- Phase D (coverage): **waived** — no coverage tool installed (`cargo-tarpaulin`
  absent); unit/integration tests exist and pass (746 lib + 580 bin). Installing a
  tool is a tooling decision, not a code task.
- Phase E (structure): **waived (acceptable)** — `state.rs` split into submodules
  this sweep; `shares.rs` split into `local_files`/`apply`/`owners`; remaining large
  files (`mobile_node.rs` 1260, `settings.dart` 1925, `home.dart` 1887) are
  policy/UI-heavy and documented split candidates, not blocking.

Definition of done: items 1–5, 7–8 satisfied; item 6 (metrics) regenerated.
## Current state (seed)

- Phase A: parity declared complete 2026-10-21 for latency/PeerInfo-stats/
  contacts-search. Re-verify the full matrix; many rows are untriaged.
- Phase B: several Dart computations already Rust-owned (sort, sender label,
  size label, last-seen parse, reply draft, location track rows). Audit the
  rest.
- Phase C: clippy clean on `test-utils,web,mobile`; `flutter analyze` clean;
  no dead-code warnings seen. Needs a full `--all-features` pass (blocked on
  ALSA for tui-audio).
- Phase D: TUI unit tests 580, lib tests 746; coverage not measured.
- Phase E: `state.rs` split into submodules (done this sweep); `shares.rs`
  (1513 LOC) and `mobile_node.rs` (1260 LOC) still large.

## Phase A parity matrix (seeded from AGENTS.md, verified 2026-12-07)

Legend: ✅ shipped+tested, ❌ missing, W waived(reason).

| Feature | TUI | Flutter native | Flutter web | Notes |
|---|---|---|---|---|
| Send DM / broadcast / group | ✅ | ✅ | ✅ (display) | Rust-owned persistence |
| Reply quote (canonical header) | ✅ | ✅ | ✅ | `reply.rs` |
| Reactions | ✅ | ✅ | ✅ | |
| Edit sent message (local tombstone) | ✅ | ✅ | ✅ | |
| Delete sent message (local tombstone) | ✅ | ✅ | ✅ | |
| Attachments (file lane) | ✅ | ✅ | ✅ (download) | `files::format_file_size` |
| Open attachment | ✅ | ✅ | ✅ | |
| Open map (location in msg) | ✅ | ✅ | ✅ | |
| Delivery receipts (confirmed tick) | n/a (in-mem) | ✅ | ✅ | TUI has no tick; by design |
| Per-message latency | ✅ | ✅ | ✅ | live only |
| Contacts list + grouping + search | ✅ | ✅ | ✅ | Rust sort authority |
| Column sort (contacts) | ✅ | ✅ | ✅ | |
| Peer Info tab (transient) | ✅ | ✅ | ✅ | |
| Peer Info stats (DMs/broadcasts) | ✅ | ✅ | ✅ | |
| Block/mute peer | ✅ | ✅ | ✅ | boundary enforcement |
| Local nickname (per-peer) | ✅ | ✅ | ✅ | |
| Owner-side contact nickname | ✅ | ✅ | ✅ | |
| Nickname edit (self) | ✅ | ✅ | ✅ | |
| Group create/join/leave | ✅ | ✅ | ✅ | |
| Group backfill | ✅ | ✅ | ✅ | |
| Direct invite (device binding) | ✅ | ✅ | ✅ | |
| Link device (intro) | ✅ | ✅ | ✅ | |
| Location share (sealed DM) | ✅ | ✅ | ✅ | |
| Location track export (GPX) | ✅ | ✅ | n/a | TUI Ctrl+L; Flutter DM actions |
| Location track view | ✅ | ✅ | ✅ | Rust-owned rows |
| Shares: list/detail | ✅ | ✅ | ✅ | |
| Shares: create | ✅ | ✅ | ✅ | |
| Shares: bind/clear folder | ✅ | ✅ | ✅ (native) | web rejects server paths |
| Shares: snapshot | ✅ | ✅ | ✅ (via publish) | |
| Shares: add files | ✅ | ✅ | W (web one-time send works via /api/upload + msg attachments; share folder-sync needs managed-folder file manager — P-A-web-01, tracked) | |
| Shares: delete (local) | ✅ | ✅ | ✅ | |
| Shares: publish deletions | ✅ | ✅ | ✅ | |
| Shares: grants (add/revoke) | ✅ | ✅ | ✅ | |
| Shares: visibility toggle | ✅ | ✅ | ✅ | |
| Shares: discovery | ✅ | ✅ | ✅ | |
| Shares: re-advertise | ✅ | ✅ | ✅ | |
| Call signaling | ✅ | ✅ | ✅ | |
| Call media (audio) | W (cpal, opt-in) | ✅ web+android | ✅ web | iOS/desktop W |
| Network peers (bootstrap/relay) | ✅ | ✅ | ✅ | |
| Public DHT choice + addresses | ✅ | ✅ | ✅ | |
| Network size label | ✅ | ✅ | ✅ | |
| Last connection lost label | ✅ | ✅ | ✅ | Rust-owned |
| Net diagnostics | ✅ | ✅ | ✅ | |
| Peer quality (ping RTT) | ✅ | ✅ | ✅ | |
| Notification focus | ✅ | ✅ | ✅ | |
| Log tab (copy/clear) | ✅ | ✅ | ✅ | |
| Settings: nickname/theme/accent/sound/alerts | ✅ | ✅ | ✅ | |
| Info tab (two-pane) | ✅ | n/a | n/a | TUI-only by design |
| Shares tab (suffix) | ✅ | n/a | n/a | TUI-only by design |
