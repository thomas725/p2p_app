# `peer_id` → `device_id` rename — migration plan

Status: **in progress** (drafted 2027-01-01; stage 1 landed, plus stage-2
internal slices: `CallSession`/`MediaSession`, the TUI
device-binding/friend-request prompt structs, the TUI contacts-table
row (`PeerTableRow`/`ContactTableRowRef`), `TabContent::device_id`, the
render-only `SettingsLine`, the internal `BoundDeviceRow` trait,
`ContactRow::best_device_id`, `TuiRenderState`'s
`nickname_device_id`/`typing_device_ids`/`connected_device_ids`/
`message_device_ids`, the connected-tracker accessors,
`settings_device_target`, `settings_click_device_target`,
`group_message_device_ids`, `share_device_ids`, the
`selected/share_device_selection` family, `selected_contact_device_id`,
and the internal `sort_device_ids`/`canonical_device_ids` helpers now
use `device_id`). The
rename itself is a
compatibility-touching change and must not be started as a drive-by. This
doc records the measured blast radius and the staged order that keeps every
intermediate tree green and interop-safe.

## Why

UI labels already say "Device ID": a `peer_id` is the per-install libp2p
identity (one device of an account), while `user_id` is the account. The
internal name causes recurring confusion (e.g. DM partners mistaken for
devices). The rename makes the code say what the UI already says.

## Measured blast radius (2027-01-01)

| Surface | Count |
|---|---|
| `peer_id` tokens in `src/` (excl. generated) | ~1,914 |
| `peer_id` tokens in Dart sources | ~14 (+ generated) |
| `device_id` today | ~16 (mostly other-device helpers) |
| DB columns named `peer_id` | 8 tables |
| Wire fields named `peer_id` | 4 structs |

## Hard compatibility constraints

1. **Wire format is a protocol.** `DirectMessage`/`BroadcastMessage`/
   `GroupMessage`/events serialize `peer_id` field names on the libp2p
   lanes. Renaming a serde field breaks interop with every older peer.
   → Keep wire names; rename Rust fields with
   `#[serde(rename = "peer_id")]` (or an alias) so the bytes never change.
   Deletes are only possible at a protocol-version bump.
2. **DB columns are durable.** Renaming a column needs a migration
   (`ALTER TABLE … RENAME COLUMN`, SQLite ≥ 3.25) plus hand-updated
   `schema.rs`/`models_*` (diesel artifacts are hand-maintained here —
   `diesel_generate.sh` must not run). Existing installs must migrate in
   place; there is no user-wipe path.
3. **FRB/web surface is an API.** Dart and web JSON use `peerId` params.
   Renaming to `deviceId` breaks both transports at once.
   → Rename last, behind the internal rename, accepting the generated-code
   churn in one commit.
4. **Kotlin** only relays ids opaquely (no `peer_id` fields) — no change
   needed beyond regen.

## Staged order (each stage green + committed separately)

1. **Types first (no wire/DB change):** introduce `device_id` type aliases/
   accessors at the seams (peer structs, `fmt::peer_id_suffix` keeps its
   name as the canonical tail rule), rename local variables in the
   identity/device-binding code paths. Zero format change.
2. **Rust internals sweep:** rename fields/locals/functions
   (`peer_id` → `device_id`) in non-wire, non-DB code (swarm handler,
   mobile_node DTOs internal fields, TUI state). Wire structs keep
   `#[serde(rename = "peer_id")]`.
3. **DB migration:** one migration renaming the 8 `peer_id` columns to
   `device_id`, schema/models updated by hand in the same commit;
   `PRAGMA integrity_check` + full test suite on a migrated fixture DB.
4. **FRB/web surface:** rename params/fields to `deviceId` in one commit
   (regen + Dart call sites + web params + drift guards). This is the
   only user-visible break; ship it with the stage-3 migration note.
5. **Docs sweep:** backlog/architecture/identity docs; archive this plan.

## Explicit non-goals

- No protocol-version bump in this rename (wire names stay `peer_id`).
- No `user_id` changes (account id keeps its name).
- No renaming of `PeerId` the libp2p type — the rename targets our
  `peer_id` *fields*, not libp2p's type.

## Verification per stage

`cargo ct` (clippy all-targets/all-features) + `cargo test --all-features`
for stages 1–3; stage 4 additionally `flutter analyze` +
`flutter test` and the web dispatch tests. Stage 3 needs a pre-migration
DB fixture test proving an old-schema DB opens, migrates, and reads back.
