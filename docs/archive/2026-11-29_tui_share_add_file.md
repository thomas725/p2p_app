> **ARCHIVED** — historical record, not current behaviour.

# TUI share add-file action (2026-11-29)

The TUI Shares tab could bind a folder and snapshot the whole tree, but it had
no way to add one explicit file without re-snapshotting everything. This slice
adds a typed-path `A` prompt whose validation, path resolution, blob storage and
manifest versioning all live in the canonical Rust store. No FRB/web method,
wire field or Dart/Kotlin change was needed.

## What shipped

- `shares::add_file_to_share(share_id, expected_owner_user_id, file_path)` is
  the single policy boundary. It refuses a peer-owned share, a share with no
  bound local folder, an absolute path outside that folder, a symlinked
  component, a non-regular file and a stale cached manifest. It stores the
  bytes in the content-addressed blob store, replaces an entry with the same
  relative path, sorts the manifest, bumps the revision and saves it through
  the same `save_manifest` used by snapshots and deletion revisions.
- `A` on the Shares tab opens a modal editor that captures the highlighted
  share id. `Enter` commits through the canonical helper and re-highlights the
  share after the store reload; a rejected path keeps the typed text open with
  the Rust error visible. `Esc` cancels without touching the store. The prompt
  owns navigation keys, the wheel and tab switching while it is open.
- The detail pane and shortcut bar document `A` alongside `b`/`s`/`u`, and the
  input title tells the user that the path is resolved inside the bound folder.

## Design decisions

- **Typed path, not a native picker.** The TUI has no portable picker API; a
  typed path keeps the action native-only while Rust decides whether it is safe.
  Paths are absolute or relative to the bound root, never to the process working
  directory, so the prompt behaves the same wherever the TUI was launched.
  Re-adding an edited file replaces its blob and still bumps the revision, so it
  can be published with the same `u` workflow as a snapshot.
- **Captured target.** The share id is stored when the prompt opens, so a share
  event, manual reload or cursor move cannot retarget the write.
- **Fail closed.** Ownership, root, path components and file type are checked
  before the blob is stored; every rejection leaves the manifest untouched.
- **No transport churn.** The terminal binary already owns the canonical store,
  so no generated Dart, web dispatch method or JSON surface was added.

## Tests

- `unit_shares.rs` — a nested relative file is stored as a revision-1 entry and
  replaced at revision 2; wrong owner, outside path, missing file, unknown
  share and symlinked file are all rejected without changing the revision.
- `unit_bin_tui_input_processor.rs` — a real key session opens the prompt with
  its target captured, keeps navigation/wheel inert, rejects an outside path
  while keeping the editor open, commits after a simulated reload and cursor
  move, re-highlights the committed share, and leaves the store untouched on
  `Esc`. The shortcut bar assertion covers the new `A` hint.

## Verification

`cargo fmt --all -- --check`, `cargo check --all-targets --features test-utils`,
`cargo clippy --all-targets --features test-utils -- -D warnings`, the full
`cargo test --features test-utils` suite, and `python3 scripts/check_docs_links.py`
all pass. CI's all-features gate remains authoritative here: local `alsa-sys`
cannot build without system ALSA headers. No FRB/web binding changed, so
dispatch parity is unaffected.

## Related records

- [`2026-11-27_tui_share_folder_binding.md`](2026-11-27_tui_share_folder_binding.md)
- [`2026-11-27_tui_share_creation.md`](2026-11-27_tui_share_creation.md)
- [`../files_attachments.md`](../files_attachments.md)
