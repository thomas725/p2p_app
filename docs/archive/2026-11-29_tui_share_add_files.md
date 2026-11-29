> **ARCHIVED** — historical record, not current behaviour.

# TUI shares add explicit local files (2026-11-29)

The TUI Shares tab could bind a folder and snapshot it, but it had no way to add
local files without adopting a folder first. This slice closes that gap with a
captured-target path prompt and one canonical Rust helper; no FRB/web binding
is needed because the action stays local to the native terminal client. It
supersedes the earlier bound-folder-only `2026-11-29_tui_share_add_file.md`
rewrite, keeping its path-safety ideas while removing the root/owner restriction.

## What shipped

- `shares::add_files_to_share(share_id, &[String])` is the single write path. It
  reads the current share and cached manifest from the canonical store and
  refuses a missing or unparseable manifest whose revision no longer matches
  the share row. A source inside the bound folder keeps its relative layout; any
  other absolute or CWD-relative path is flattened to its validated basename.
  Every traversed component is checked for symlinks before the final node is
  checked for the regular-file rule, so a link cannot publish bytes from a path
  the operator never saw. Account ownership and the bound root are deliberately
  not checked: staging bytes locally is harmless and the receiving peer still
  owns the ACL and stale-write decision on publish.
- Bytes go through the content-addressed blob store. Duplicate manifest paths
  (including repeated basenames) collapse with the last source winning, entries
  are sorted by path, the entry cap is checked before any blob work, the
  revision is bumped and the result is committed with the same `save_manifest`
  used by snapshots and deletion revisions.
- `A` on the Shares tab opens `InputMode::AddingShareFiles`. The share id is
  captured in the same `AppState::share_prompt_target` slot used by folder
  binding (`b`), so one capture rule serves both editors and a share-event
  reload or cursor move cannot redirect the write. Enter calls the Rust helper
  directly; a rejected source keeps the typed text and shows the Rust error in
  a popup. Esc and `finalize_tab_input` cancel without touching the store.
- Shared modal-editor ownership covers Tab, arrows, the wheel and the bind /
  snapshot / grant shortcuts. The input section title names the captured share,
  and the Shares detail pane, bottom shortcut bar and in-app help all document
  `A` distinctly from the existing lowercase `a` add-grant key.

## Verification

- Core tests cover bound-folder relative paths, arbitrary local sources,
  duplicate-basename replacement, revision bumps, blob references,
  missing/directory/unsafe sources, symlinked final nodes and symlinked parent
  components, peer-owned targets, unknown shares and a stale cached manifest.
- Real-key TUI sessions cover the `A` render hint, modal inertness, a reloaded
  and moved selection, a rejected path that keeps its text, and a successful add
  that re-highlights the captured share with a visible notice and no swarm
  command. State and render-loop tests cover capture, cancel and prompt title.
- The updated shortcut-string assertions in the input-processor and render
  integration suites pass. No Dart or web dispatch surface changed.
