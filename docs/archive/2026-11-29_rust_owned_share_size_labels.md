> **ARCHIVED** — historical record, not current behaviour.

# Rust-owned share file-size labels (2026-11-29)

The attachment lane already renders every file chip through Rust's single
`files::format_file_size` (binary units, at most one decimal, trailing `.0`
dropped), and Flutter displays the label Rust attaches to
`MobileAttachment::size_label`. Share manifests were the last place that broke
that rule: `ShareEntry` carried only a raw byte count, and Flutter's share list
and publish editor printed `'${entry.size.toInt()} B'` — so a 1 MiB file showed
as `1048576 B` in Flutter while the TUI rendered the canonical `1 MiB`.

## What changed

- `ShareEntry` gained a derived `size_label: String`, built only by the new
  `ShareEntry::new` constructor through `crate::files::format_file_size`. Every
  construction site (folder snapshots, JSON conversions, tests) now goes through
  it, so no caller can leave the label stale.
- The label is `#[serde(skip)]` on the domain type: the `/p2p-chat/shares/1.0.0`
  wire format and the stored `manifest_json` keep `size` as the sole authority.
  `#[serde(from = "ShareEntryFields")]` recomputes the label on every deserialize
  boundary, so a manifest written before this change (or received from an older
  peer, including one carrying a stale label) renders correctly.
- The browser/event DTO (`shares_json::ShareEntryJson`) exposes `sizeLabel` in
  camelCase; Rust fills it from the canonical formatter, and Dart's
  `shareEntryFromJson` / `shareManifestToJson` carry it in both directions.
- Both Flutter display sites now print `entry.sizeLabel`; all Dart
  `ShareEntry(...)` constructors in tests pass the label explicitly.
- FRB bindings were regenerated with `flutter_rust_bridge_codegen` 2.13.0 and
  the generated file's clippy allow header was restored per the regeneration
  protocol.

## Verification

`cargo fmt --all -- --check`, clippy with the full test feature set (exit 0, no
warnings), all Rust suites, `dart format`, `flutter analyze`, 297 Flutter tests
and `flutter build web --no-wasm-dry-run` all pass. Unit coverage checks the
derived label, its recomputation on deserialize (including a stale incoming
label), the absence of `size_label` on the stored wire, and the camelCase
frontend round-trip.
