> **ARCHIVED** — historical record, not current behaviour.

# Flutter share-detail reload generation (2026-11-29)

Following Home's canonical share row made `ShareDetailScreen` start a fresh
manifest/grant read whenever a revision arrived while the route was open. Two
reads could then overlap: a slow read of the old revision could finish last and
overwrite the newer snapshot (or its error), leaving the detail page showing a
manifest that no longer matched the row above it.

## What shipped

- `_ShareDetailScreenState` increments a `_reloadGeneration` at the start of
  every `_reload`, including row-notice refreshes and action completions. A
  load writes its manifest/grants only when its generation is still current and
  the widget is mounted.
- A widget regression holds both reads of two revisions open with `Completer`s,
  resolves the newer one first, then resolves the older one and asserts the
  newer path and grant remain visible.

## Why this shape

The canonical store is read through injected loaders on every transport, so the
fix belongs in the one widget that owns the snapshot state — not in Rust, Home
or the transport layer. A generation counter is enough because every reload has
the same share id; there is no cross-share race to disambiguate.

## Coverage

- `test/widget/share_list_test.dart`: stale manifest/grant results cannot
  replace a newer snapshot after a live row change.
- `dart format`, `flutter analyze`, focused share tests and the full Flutter
  suite (328 tests) pass. No Rust or FRB/web surface changed.
