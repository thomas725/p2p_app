> **ARCHIVED** — historical record, not current behaviour.

# Flutter can publish a cached share snapshot (2026-11-29)

The TUI's Shares tab submits a fresh, non-initial cached manifest with `u`.
Flutter's detail route could only publish a *deletion* revision: it rebuilt the
candidate through `reviseShareManifestForDeletion` and submitted that. The
transport already carried `publishShareSnapshot` on both FRB and web, so the
missing piece was UI only.

## What shipped

- `SharePublishSection` now offers two submissions against the same peer picker
  and the same Rust-bound `onPublish` callback:
  - **Publish deletion** — unchanged; Rust builds the next revision from its
    canonical snapshot.
  - **Publish snapshot** — sends the loaded cached manifest verbatim with
    `baseRevision = manifest.revision - 1`, mirroring the TUI's `u`. Revision
    `0` (the initial share row, before the first snapshot) has no base and is
    disabled; revision `1` publishes against base `0`.
- Both paths share one busy/error/status/completion handler. The action
  returns the revision it actually submitted, so the success line names either
  the revised deletion manifest or the cached snapshot.
- The cached manifest is loaded from Rust (`loadShareManifest` → `share.manifest`).
  Dart never builds or edits a manifest; ACLs, canonicalization and stale-base
  rejection stay in the receiving Rust peer. The browser can publish a cached
  snapshot (no filesystem path needed) but still cannot create one.

## Tests

`share_publish_test.dart` covers the previous revision/base pair, the revision-1
boundary, the revision-0 guard, inline failure, peer selection and stale/missing
manifest guards. `share_list_test.dart` adds a detail-route test proving the
loaded manifest is submitted unchanged. All pass along with `flutter analyze`,
`flutter build web --no-wasm-dry-run`, clippy and the 27 Rust test suites.
